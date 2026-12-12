import {AnimationMixer,AnimationClip,Box3,Group,LoopOnce,LoopRepeat,PropertyBinding,Skeleton,Vector3} from 'three';
import {FBXLoader} from 'three/addons/loaders/FBXLoader.js';
import {clone,retargetClip} from 'three/addons/utils/SkeletonUtils.js';

export const canonicalBoneName=name=>name.replace(/^mixamorig\d*[:_]?/i,'');
function skin(root){let best=null;root.traverse(o=>{if(o.isSkinnedMesh&&(!best||o.skeleton.bones.length>best.skeleton.bones.length))best=o;});if(!best)throw new Error('Scheletro non trovato nel modello');return best;}
function rig(root){
 skin(root);const bones=new Map();root.traverse(o=>{if(o.isBone&&!bones.has(o.name))bones.set(o.name,o);});
 // FBXLoader may insert an inner skinning bone beneath an animated bone with
 // the same name. Use the first (animated) node, as PropertyBinding does.
 root.skeleton=new Skeleton([...bones.values()]);return root;
}
function uniformClip(clip,fps){
 const count=Math.max(2,Math.floor(clip.duration*fps)+1);
 const times=Float32Array.from({length:count},(_,i)=>i/fps);
 const tracks=clip.tracks.map(track=>{
  const size=track.getValueSize(),values=new Float32Array(count*size),interpolant=track.createInterpolant();
  for(let i=0;i<count;i++)values.set(interpolant.evaluate(times[i]),i*size);
  const name=track.name.replace(/^\.bones\[([^\]]+)\]\./,'$1.');
  return new track.constructor(name,times,values,track.getInterpolation());
 });
 return new AnimationClip(clip.name,times.at(-1),tracks);
}

/** One shared source FBX, adapted in memory to the selected character. */
export function prepareSharedClip(clip,sourceModel,targetModel,{retarget=true,inPlace=true,fps=60}={}){
 if(!clip?.tracks.length||!(clip.duration>0))throw new Error('Clip priva di animazione utilizzabile');
 const source=clone(sourceModel),target=clone(targetModel);
 source.updateMatrixWorld(true);target.updateMatrixWorld(true);
 const sourceSkin=rig(source),targetSkin=rig(target);
 sourceSkin.skeleton.pose();targetSkin.skeleton.pose();
 source.updateMatrixWorld(true);target.updateMatrixWorld(true);
 const sourceBones=new Map(sourceSkin.skeleton.bones.map(b=>[canonicalBoneName(b.name),b]));
 const names={};
 for(const bone of targetSkin.skeleton.bones){const match=sourceBones.get(canonicalBoneName(bone.name));if(!match)throw new Error('Osso incompatibile: '+bone.name);names[bone.name]=match.name;}
 const sourceHip=sourceBones.get('Hips'),targetHip=targetSkin.skeleton.bones.find(b=>canonicalBoneName(b.name)==='Hips');
 if(!sourceHip||!targetHip)throw new Error('Osso Hips non trovato');
 let result;
 if(retarget){
  const sourceHeight=Math.abs(sourceHip.getWorldPosition(new Vector3()).y),targetHeight=Math.abs(targetHip.getWorldPosition(new Vector3()).y);
  result=retargetClip(targetSkin,sourceSkin.skeleton,clip,{names,hip:sourceHip.name,fps,preserveBonePositions:true,scale:sourceHeight>0?targetHeight/sourceHeight:1,hipInfluence:new Vector3(inPlace?0:1,1,inPlace?0:1)});
 }else result=clip.clone();
 result=uniformClip(result,fps);
 if(inPlace){
  for(const track of result.tracks){const binding=PropertyBinding.parseTrackName(track.name);if(binding.nodeName===targetHip.name&&binding.propertyName==='position')for(let i=0;i<track.values.length;i+=3){track.values[i]=0;track.values[i+2]=0;}}
 }
 return result;
}

/** Call update(deltaSeconds) in the application's render loop. */
export class MovimentoController extends EventTarget{
 constructor({baseURL=new URL('./',import.meta.url),height=1.75,inPlace=true,blendSeconds=.18}={}){
  super();this.baseURL=new URL(baseURL,globalThis.location?.href||import.meta.url);this.height=height;this.inPlace=inPlace;this.blendSeconds=blendSeconds;
  this.loader=new FBXLoader();this.models=new Map();this.actors=new Map();this.clips=new Map();this.ready=null;
 }
 async init({refresh=false}={}){
  if(!this.ready||refresh)this.ready=fetch(new URL('indice.json',this.baseURL),{cache:'no-store'}).then(async r=>{if(!r.ok)throw new Error('Indice non disponibile');this.index=await r.json();return this;});
  return this.ready;
 }
 async model(slug){
  await this.init();if(!this.index.models[slug])throw new Error('Personaggio non disponibile: '+slug);
  if(!this.models.has(slug))this.models.set(slug,this.loader.loadAsync(new URL(this.index.models[slug].file,this.baseURL).href));
  return this.models.get(slug);
 }
 async loadCharacter(slug){
  if(this.actors.has(slug))return this.actors.get(slug).object;
  const model=clone(await this.model(slug)),object=new Group();object.name=slug;object.add(model);model.updateMatrixWorld(true);
  if(this.height){const bounds=new Box3().setFromObject(model),size=bounds.getSize(new Vector3()),center=bounds.getCenter(new Vector3());if(size.y>0){const scale=this.height/size.y;object.scale.setScalar(scale);object.position.set(-center.x*scale,-bounds.min.y*scale,-center.z*scale);}}
  const mixer=new AnimationMixer(model),actor={object,model,mixer,current:null,currentEntry:null};this.actors.set(slug,actor);
  mixer.addEventListener('finished',event=>{if(event.action===actor.current){this.dispatchEvent(new CustomEvent('finished',{detail:{personaggio:slug,animation_id:actor.currentEntry?.id}}));}});
  return object;
 }
 async listActions(){await this.init();return Object.entries(this.index.aliases).map(([azione,ids])=>({azione,varianti:ids.map(id=>{const a=this.index.actions[id];return {id,nome:a.display_name_it,descrizione_originale:a.source_description_en,tags:a.tags,loopable:a.loopable,da_verificare:a.classification_needs_review};})}));}
 async execute({personaggio,azione,velocita,tags=[],variante_id,ripeti=false}){
  await this.init();const ids=this.index.aliases[azione]||this.index.groups[azione]||[];
  let choices=ids.map(id=>this.index.actions[id]).filter(a=>tags.every(tag=>a.tags.includes(tag)));
  if(variante_id)choices=choices.filter(a=>a.id===variante_id);
  choices.sort((a,b)=>Number(a.classification_needs_review)-Number(b.classification_needs_review)||a.id.localeCompare(b.id));
  const entry=choices[0];if(!entry)throw new Error('Azione o variante non disponibile: '+azione);
  if(ripeti&&entry.loopable!==true)throw new Error('Ripetizione non verificata per questa clip');
  const speed=velocita??entry.suggested_playback_speed??2;if(!Number.isFinite(speed)||speed<.25||speed>3)throw new Error('Velocita consentita: 0.25–3');
  await this.loadCharacter(personaggio);const actor=this.actors.get(personaggio),key=personaggio+':'+entry.id;
  if(!this.clips.has(key)){
   const data=await this.loader.loadAsync(new URL(entry.file,this.baseURL).href),clip=data.animations.find(c=>c.tracks.length&&c.duration>0);
   if(!clip)throw new Error('Nessuna animazione nel file');
   const source=await this.model(this.index.source_character);
   this.clips.set(key,prepareSharedClip(clip,source,await this.model(personaggio),{retarget:personaggio!==this.index.source_character,inPlace:this.inPlace,fps:60}));
  }
  const action=actor.mixer.clipAction(this.clips.get(key));
  if(actor.current&&actor.current!==action)actor.current.fadeOut(this.blendSeconds);
  action.reset().setEffectiveTimeScale(speed).setEffectiveWeight(1).setLoop(ripeti?LoopRepeat:LoopOnce,ripeti?Infinity:1);action.clampWhenFinished=!ripeti;action.fadeIn(this.blendSeconds).play();
  actor.current=action;actor.currentEntry=entry;
  return {ok:true,personaggio,azione,animation_id:entry.id,file:entry.file,velocita:speed,ripeti,retargeted:personaggio!==this.index.source_character};
 }
 update(deltaSeconds){if(!Number.isFinite(deltaSeconds)||deltaSeconds<0)return;for(const actor of this.actors.values())actor.mixer.update(Math.min(deltaSeconds,.1));}
}
