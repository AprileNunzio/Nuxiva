# Due personaggi, una libreria di movimenti

I modelli sono `../personaggi/leonard/leonard.fbx` e `../personaggi/eve/eve.fbx`. Le animazioni leggere a 60 FPS sono presenti una sola volta in questa directory, organizzate per azione. La sorgente delle clip e lo scheletro di Leonard. Eve richiede retargeting: i due modelli hanno 65 ossa con gerarchia corrispondente, ma prefissi, proporzioni e pose di riposo differenti.

## Collegamento a Three.js

Il modulo `controller_threejs.mjs` usa `three` e gli addon ufficiali FBXLoader/SkeletonUtils. La versione usata per le prove e 0.187.0. L'applicazione deve fornire Three.js tramite il proprio bundler o import map, e servire gli asset via HTTP.

```js
import { MovimentoController } from './animazioni_60fps/controller_threejs.mjs';

const movimenti = new MovimentoController({ baseURL: '/animazioni_60fps/' });
scene.add(await movimenti.loadCharacter('eve'));

// Nel ciclo di rendering esistente:
// movimenti.update(deltaSeconds);

await movimenti.execute({
  personaggio: 'eve',
  azione: 'salutare',
  velocita: 2,
  ripeti: false
});
```

Lo stesso comando con `personaggio: 'leonard'` riutilizza lo stesso file di animazione. Il controller adatta Eve in memoria e non crea una seconda libreria su disco.

## Come l'AI sceglie il movimento

L'AI interpreta la richiesta della persona, consulta `await movimenti.listActions()` e produce un comando conforme a `schema_comando.json`. Il programma passa il comando a `movimenti.execute(comando)`. Le cartelle, da sole, non interpretano il linguaggio naturale.

Esempi:
- “Eve, saluta” → `{"personaggio":"eve","azione":"salutare","velocita":2}`.
- “Leonard, cammina indietro” → `{"personaggio":"leonard","azione":"camminare","tags":["indietro"],"velocita":2}` solo se quella variante e disponibile.
- “Continua a camminare” → aggiungere `"ripeti":true` solo per una variante con `loopable:true`.

Non inventare nomi di file o identificativi. Gli alias restituiscono varianti: scegliere in base a nome, descrizione originale, tag e possibilita di ripetizione. Se l'azione non e ancora disponibile, segnalarlo e aggiornare il catalogo con `movimenti.init({refresh:true})`. Le descrizioni e le classificazioni automatiche restano provvisorie fino alla verifica visiva.

`indice.json` elenca solo file pronti. `categorie.json` descrive la tassonomia, anche per categorie che non hanno ancora clip disponibili; le cartelle vengono create soltanto quando contengono file.

## Limiti concreti

Il controller riproduce movimenti e transizioni. L'impostazione predefinita `inPlace:true` mantiene fermo lo spostamento orizzontale del bacino: la navigazione verso oggetti, gli ostacoli e la posizione del personaggio nella scena spettano al programma dell'agente. Per preservare lo spostamento della clip usare `inPlace:false` e coordinare il root motion con la navigazione.

Con `height` il modello viene scalato nel contenitore visivo; il valore predefinito e 1.75 unita. I clip originali restano a 60 FPS; la velocita 2x accelera la riproduzione. Al termine di una clip il controller emette `finished`: l'app puo passare a `idle` o all'azione successiva.

Prove effettuate: importazione dei file reali, collegamento delle ossa, movimento di camminata e saluto su entrambi i personaggi, valori finiti e campionamento uniforme. Il test automatico non comprende rendering, texture, contatti dei piedi o verifica visiva di tutto il catalogo. FBXLoader segnala alcune mappe materiale non supportate e riduce a quattro le influenze di skinning in alcuni vertici del modello Leonard.
