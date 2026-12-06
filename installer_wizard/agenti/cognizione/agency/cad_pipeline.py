import asyncio
import json
import logging
import math
import os
import shutil
import site
import tempfile
from pathlib import Path

from agenti.agency import blender_forge, workspace

log = logging.getLogger("nuxiva.agency.cad")
BLENDER_TIMEOUT = 110
CM_TO_M = 0.01


def _num(value, default: float = 0.0) -> float:
    try:
        val = float(value)
        return val if math.isfinite(val) else default
    except (TypeError, ValueError):
        return default


def _vec3(value, default: tuple[float, float, float]) -> list[float]:
    if isinstance(value, (list, tuple)) and len(value) >= 3:
        return [_num(value[0], default[0]), _num(value[1], default[1]), _num(value[2], default[2])]
    return list(default)


def _rgba(color) -> list[float]:
    text = str(color or "#9aa4b2").lstrip("#")
    if len(text) == 3:
        text = "".join(c * 2 for c in text)
    if len(text) == 6:
        try:
            return [int(text[0:2], 16) / 255.0, int(text[2:4], 16) / 255.0, int(text[4:6], 16) / 255.0, 1.0]
        except ValueError:
            pass
    return [0.6, 0.64, 0.7, 1.0]


def _safe_parts(scene: dict) -> list[dict]:
    out = []
    for idx, raw in enumerate(scene.get("parts") or []):
        if not isinstance(raw, dict):
            continue
        shape = str(raw.get("shape") or "box").lower()
        size = _vec3(raw.get("size"), (10.0, 10.0, 10.0))
        pos = _vec3(raw.get("at") or raw.get("position"), (0.0, 0.0, 0.0))
        rot = _vec3(raw.get("rot") or raw.get("rotation"), (0.0, 0.0, 0.0))
        radius = max(0.05, _num(raw.get("r") if "r" in raw else raw.get("radius"), 4.0))
        height = max(0.05, _num(raw.get("h") if "h" in raw else raw.get("height"), 10.0))
        tube = max(0.02, _num(raw.get("t") if "t" in raw else raw.get("tube"), 1.0))
        metal = max(0.0, min(1.0, 0.85 if raw.get("metal") is True else _num(raw.get("metal"), 0.2)))
        rough = max(0.05, min(1.0, _num(raw.get("rough") if "rough" in raw else raw.get("roughness"), 0.35 if metal > 0.5 else 0.6)))
        label = str(raw.get("label") or raw.get("name") or f"part_{idx + 1}")[:64]
        group = str(raw.get("group") or "Assembly")[:48]
        out.append({
            "name": f"{idx:02d}_{label}",
            "label": label,
            "group": group,
            "shape": shape,
            "size": size,
            "pos": pos,
            "rot": rot,
            "radius": radius,
            "height": height,
            "tube": tube,
            "rgba": _rgba(raw.get("color")),
            "metal": metal,
            "rough": rough,
        })
    return out[:64]


def generate_blender_script(scene: dict, out_glb: str, out_stl: str, out_obj: str, detail_level: int = 2) -> str:
    level = max(1, min(3, int(detail_level)))
    verts = 32 if level == 1 else (48 if level == 2 else 64)
    bevel_segs = 1 if level == 1 else (2 if level == 2 else 4)
    payload = json.dumps({
        "parts": _safe_parts(scene),
        "glb": out_glb,
        "stl": out_stl,
        "obj": out_obj,
        "verts": verts,
        "bevel_segs": bevel_segs,
        "level": level,
        "scale": CM_TO_M,
    }, ensure_ascii=False)
    lines = [
        "import bpy, json, math",
        f"DATA = json.loads({payload!r})",
        "bpy.ops.wm.read_factory_settings(use_empty=True)",
        "root = bpy.context.scene.collection",
        "groups = {}",
        "def collection_of(name):",
        "    if name not in groups:",
        "        col = bpy.data.collections.new(name)",
        "        root.children.link(col)",
        "        groups[name] = col",
        "    return groups[name]",
        "def make_mat(name, rgba, metal, rough):",
        "    mat = bpy.data.materials.new(name=name)",
        "    mat.use_nodes = True",
        "    bsdf = mat.node_tree.nodes.get('Principled BSDF')",
        "    if bsdf:",
        "        bsdf.inputs['Base Color'].default_value = rgba",
        "        bsdf.inputs['Metallic'].default_value = metal",
        "        bsdf.inputs['Roughness'].default_value = rough",
        "        if 'Coat Weight' in bsdf.inputs:",
        "            bsdf.inputs['Coat Weight'].default_value = 0.45 if metal > 0.4 else 0.12",
        "    return mat",
        "s = DATA['scale']",
        "v = DATA['verts']",
        "for p in DATA['parts']:",
        "    sh = p['shape']",
        "    pos = (p['pos'][0] * s, -p['pos'][2] * s, p['pos'][1] * s)",
        "    if sh in ('cylinder', 'capsule', 'helix'):",
        "        bpy.ops.mesh.primitive_cylinder_add(vertices=v, radius=p['radius'] * s, depth=p['height'] * s, location=pos)",
        "    elif sh == 'cone':",
        "        bpy.ops.mesh.primitive_cone_add(vertices=v, radius1=p['radius'] * s, radius2=0.0, depth=p['height'] * s, location=pos)",
        "    elif sh == 'sphere':",
        "        bpy.ops.mesh.primitive_uv_sphere_add(segments=v, ring_count=max(16, v // 2), radius=p['radius'] * s, location=pos)",
        "    elif sh == 'torus':",
        "        bpy.ops.mesh.primitive_torus_add(major_segments=v, minor_segments=max(16, v // 2), major_radius=p['radius'] * s, minor_radius=p['tube'] * s, location=pos)",
        "    else:",
        "        bpy.ops.mesh.primitive_cube_add(size=1.0, location=pos)",
        "        bpy.context.active_object.scale = (max(0.002, p['size'][0] * s), max(0.002, p['size'][2] * s), max(0.002, p['size'][1] * s))",
        "        bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)",
        "    obj = bpy.context.active_object",
        "    obj.name = p['name']",
        "    obj.rotation_euler = (math.radians(p['rot'][0]), math.radians(-p['rot'][2]), math.radians(p['rot'][1]))",
        "    if DATA['level'] >= 2 and sh in ('box', 'wedge', 'cylinder', 'extrude'):",
        "        bev = obj.modifiers.new(name='Bevel', type='BEVEL')",
        "        bev.width = max(0.0008, min(0.004, min(p['size']) * s * 0.04))",
        "        bev.segments = DATA['bevel_segs']",
        "        bev.limit_method = 'ANGLE'",
        "    bpy.ops.object.shade_smooth()",
        "    mat = make_mat(f\"mat_{p['name']}\", p['rgba'], p['metal'], p['rough'])",
        "    obj.data.materials.append(mat)",
        "    target_col = collection_of(p['group'])",
        "    for old_col in list(obj.users_collection):",
        "        old_col.objects.unlink(obj)",
        "    target_col.objects.link(obj)",
        "if hasattr(bpy.ops.wm, 'stl_export'):",
        "    bpy.ops.wm.stl_export(filepath=DATA['stl'])",
        "else:",
        "    bpy.ops.export_mesh.stl(filepath=DATA['stl'])",
        "if hasattr(bpy.ops.wm, 'obj_export'):",
        "    bpy.ops.wm.obj_export(filepath=DATA['obj'])",
        "else:",
        "    bpy.ops.export_scene.obj(filepath=DATA['obj'])",
        "bpy.ops.export_scene.gltf(filepath=DATA['glb'], export_format='GLB', export_apply=True)",
    ]
    return "\n".join(lines) + "\n"


def _blender_env() -> dict[str, str]:
    env = dict(os.environ)
    paths = [p for p in site.getsitepackages() if os.path.isdir(p)]
    existing = env.get("PYTHONPATH", "")
    if existing:
        paths.append(existing)
    if paths:
        env["PYTHONPATH"] = os.pathsep.join(paths)
    return env


async def run_blender(script_text: str, timeout: int = BLENDER_TIMEOUT) -> tuple[bool, dict[str, bytes], str]:
    blender = shutil.which("blender")
    if not blender:
        return False, {}, "blender_not_installed"
    with tempfile.TemporaryDirectory(prefix="nuxiva_cad_") as tmp:
        tmp_dir = Path(tmp)
        script_path = tmp_dir / "build.py"
        out_glb = tmp_dir / "model.glb"
        out_stl = tmp_dir / "model.stl"
        out_obj = tmp_dir / "model.obj"
        out_mtl = tmp_dir / "model.mtl"
        out_meta = tmp_dir / "parts_meta.json"
        rendered = (
            script_text.replace("__GLB__", str(out_glb))
            .replace("__STL__", str(out_stl))
            .replace("__OBJ__", str(out_obj))
            .replace("__META__", str(out_meta))
        )
        script_path.write_text(rendered, encoding="utf-8")
        proc = await asyncio.create_subprocess_exec(
            blender, "-b", "--factory-startup", "--python-use-system-env", "--python-exit-code", "1", "--python", str(script_path),
            stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE, env=_blender_env(),
        )
        try:
            _, stderr = await asyncio.wait_for(proc.communicate(), timeout=timeout)
        except TimeoutError:
            proc.kill()
            await proc.communicate()
            return False, {}, "blender_timeout"
        if proc.returncode != 0 or not out_glb.is_file() or out_glb.stat().st_size < 128:
            return False, {}, stderr.decode("utf-8", errors="replace")[-500:]
        blobs = {"glb": out_glb.read_bytes()}
        if out_stl.is_file():
            blobs["stl"] = out_stl.read_bytes()
        if out_obj.is_file():
            blobs["obj"] = out_obj.read_bytes()
        if out_mtl.is_file():
            blobs["mtl"] = out_mtl.read_bytes()
        if out_meta.is_file():
            blobs["meta"] = out_meta.read_bytes()
        return True, blobs, ""


def attach_project_asset(folder: str, glb_rel: str, title: str, scene: dict, engine: str = "blender") -> dict:
    from agenti.hands.holo.session import session
    out = dict(scene)
    try:
        glb_path = workspace.folder(folder) / glb_rel
        if glb_path.is_file():
            url = session.register_asset(glb_path)
            out["asset"] = {
                "url": url,
                "name": title,
                "author": "Nuxiva · Blender 4.3" if engine.startswith("blender") else "Nuxiva CAD",
                "license": "forge_local",
                "score": 96 if engine == "blender_forge" else (88 if engine == "blender" else 74),
            }
    except Exception as exc:
        log.warning("Registrazione asset GLB non riuscita per «%s»: %s", title, exc)
    return out


def project_live(title: str, scene: dict, mode: str = "realistic", explode: bool = False, device: str | None = None) -> dict:
    from agenti.hands.holo.session import session
    sid = session.begin(title, mode, device=device)
    source = "exact" if scene.get("asset") else "designed"
    session.scene_ready(sid, scene, source)
    if explode:
        session.command("explode", device=device)
    return session.brief(device=device)


async def _design_scene(subject: str, lang: str) -> tuple[str, dict]:
    from agenti.hands.holo import hd
    from agenti.hands.holo.prepare import prepare
    from agenti.models3d import generator as m3d_gen
    try:
        scene = await hd.design(subject, lang)
        if isinstance(scene, dict) and len(scene.get("parts") or []) >= 2:
            title = m3d_gen._clean_title(scene.get("title"), subject)
            scene["title"] = title
            return title, scene
    except Exception as exc:
        log.warning("Progettazione scena olografica di «%s» non riuscita, uso fallback 3D: %s", subject[:80], exc)
    title, parts, _ = await m3d_gen.design(subject)
    prepared = prepare({"title": title, "source": "model", "parts": parts})
    prepared["title"] = title
    return title, prepared


def _export_fallback(scene: dict, title: str, base: str) -> dict[str, bytes]:
    from agenti.models3d import export as m3d_export
    parts = [
        {
            "name": p["label"],
            "shape": p["shape"] if p["shape"] in ("box", "cylinder", "cone", "sphere", "torus", "capsule", "wedge") else "box",
            "size": p["size"],
            "radius": p["radius"],
            "height": p["height"],
            "tube": p["tube"],
            "position": p["pos"],
            "rotation": p["rot"],
            "color": "#{:02x}{:02x}{:02x}".format(int(p["rgba"][0] * 255), int(p["rgba"][1] * 255), int(p["rgba"][2] * 255)),
            "metal": p["metal"] > 0.4,
        }
        for p in _safe_parts(scene)
    ]
    meshes = m3d_export.build(parts)
    obj_data, mtl_data = m3d_export.obj(meshes, title, f"{base}.mtl")
    return {"glb": m3d_export.glb(meshes, title), "stl": m3d_export.stl(meshes, title), "obj": obj_data, "mtl": mtl_data}


async def _try_procedural_forge(subject: str, lang: str, detail_level: int) -> tuple[bool, dict[str, bytes], list[dict], str]:
    if not shutil.which("blender"):
        return False, {}, [], ""
    err = ""
    for _ in range(2):
        try:
            _, script = await blender_forge.forge_blender_script(subject, lang=lang, detail_level=detail_level, previous_error=err)
        except Exception as exc:
            err = str(exc)
            continue
        ok, blobs, run_err = await run_blender(script)
        if ok:
            meta_raw = blobs.pop("meta", b"")
            parts = []
            if meta_raw:
                try:
                    parsed = json.loads(meta_raw.decode("utf-8"))
                    if isinstance(parsed, list):
                        parts = [p for p in parsed if isinstance(p, dict)]
                except ValueError:
                    parts = []
            return True, blobs, parts, script
        err = run_err
    log.warning("Procedural Blender forge fallback per «%s»: %s", subject[:80], err[:240])
    return False, {}, [], ""


async def build_progressive(folder: str, subject: str, directory: str = "cad", lang: str = "it",
                            detail_level: int = 2, live: bool = True) -> dict:
    from agenti.models3d import generator as m3d_gen
    from agenti.models3d import library as m3d_lib
    rel_dir = directory.strip("/ ") or "cad"
    title = m3d_gen._clean_title(subject, subject)
    base = m3d_lib.slug(title)
    forged_ok, blobs, forged_parts, script = await _try_procedural_forge(subject, lang, detail_level)
    if forged_ok and forged_parts:
        engine = "blender_forge"
        scene = {"title": title, "source": "blender_forge", "layers": 2, "parts": forged_parts}
    else:
        title, scene = await _design_scene(subject, lang)
        base = m3d_lib.slug(title)
        script = generate_blender_script(scene, "__GLB__", "__STL__", "__OBJ__", detail_level=detail_level)
        ok, blobs, err = await run_blender(script)
        engine = "blender" if ok else "nuxiva_mesh"
        if not ok:
            if err != "blender_not_installed":
                log.warning("Blender fallback per «%s»: %s", title, err)
            blobs = _export_fallback(scene, title, base)
    workspace.write(folder, f"{rel_dir}/scene.json", json.dumps(scene, ensure_ascii=False, indent=2))
    workspace.write(folder, f"{rel_dir}/{base}_blender.py", script)
    written = [f"{rel_dir}/scene.json", f"{rel_dir}/{base}_blender.py"]
    glb_rel = ""
    for ext, blob in blobs.items():
        if ext == "meta":
            continue
        rel = f"{rel_dir}/{base}.{ext}"
        try:
            workspace.save_binary(folder, rel, blob)
        except workspace.WorkspaceError as exc:
            if ext == "glb":
                raise
            log.warning("Export secondario %s saltato per «%s»: %s", rel, title, exc)
            continue
        written.append(rel)
        if ext == "glb":
            glb_rel = rel
    if live:
        live_scene = attach_project_asset(folder, glb_rel, title, scene, engine=engine) if glb_rel else scene
        project_live(title, live_scene, mode="realistic", explode=False)
    groups = sorted({str(p.get("group") or "") for p in scene.get("parts") or [] if p.get("group")})
    manifest = {"title": title, "slug": base, "engine": engine, "stage": detail_level, "glb": glb_rel,
                "parts_count": len(scene.get("parts") or []), "groups": groups, "files": written}
    workspace.write(folder, f"{rel_dir}/manifest.json", json.dumps(manifest, ensure_ascii=False, indent=2))
    return manifest


async def refine_existing(folder: str, directory: str = "cad", detail_level: int = 3, live: bool = True, lang: str = "it") -> dict:
    from agenti.models3d import library as m3d_lib
    rel_dir = directory.strip("/ ") or "cad"
    raw = workspace.read(folder, f"{rel_dir}/scene.json", limit=512_000)
    if not raw:
        raise ValueError("cad_scene_missing")
    scene = json.loads(raw)
    title = str(scene.get("title") or "Modello 3D")
    base = m3d_lib.slug(title)
    forged_ok, blobs, forged_parts, script = await _try_procedural_forge(title, lang, detail_level)
    if forged_ok and forged_parts:
        engine = "blender_forge"
        scene = {"title": title, "source": "blender_forge", "layers": 2, "parts": forged_parts}
        workspace.write(folder, f"{rel_dir}/scene.json", json.dumps(scene, ensure_ascii=False, indent=2))
    else:
        script = generate_blender_script(scene, "__GLB__", "__STL__", "__OBJ__", detail_level=detail_level)
        ok, blobs, err = await run_blender(script)
        engine = "blender" if ok else "nuxiva_mesh"
        if not ok:
            log.warning("Refinement Blender fallback per «%s»: %s", title, err)
            blobs = _export_fallback(scene, title, base)
    workspace.write(folder, f"{rel_dir}/{base}_blender.py", script)
    written = [f"{rel_dir}/{base}_blender.py"]
    glb_rel = ""
    for ext, blob in blobs.items():
        if ext == "meta":
            continue
        rel = f"{rel_dir}/{base}.{ext}"
        try:
            workspace.save_binary(folder, rel, blob)
        except workspace.WorkspaceError as exc:
            if ext == "glb":
                raise
            log.warning("Export secondario %s saltato per «%s»: %s", rel, title, exc)
            continue
        written.append(rel)
        if ext == "glb":
            glb_rel = rel
    if live:
        live_scene = attach_project_asset(folder, glb_rel, title, scene, engine=engine) if glb_rel else scene
        project_live(title, live_scene, mode="realistic", explode=False)
    manifest = {"title": title, "slug": base, "engine": engine, "stage": detail_level, "glb": glb_rel,
                "parts_count": len(scene.get("parts") or []), "files": written}
    workspace.write(folder, f"{rel_dir}/manifest.json", json.dumps(manifest, ensure_ascii=False, indent=2))
    return manifest


def load_project_scene(folder: str) -> tuple[dict | None, dict | None]:
    raw_scene = workspace.read(folder, "cad/scene.json", limit=512_000)
    if not raw_scene:
        return None, None
    try:
        scene = json.loads(raw_scene)
    except ValueError:
        return None, None
    if not isinstance(scene, dict):
        return None, None
    raw_manifest = workspace.read(folder, "cad/manifest.json", limit=64_000)
    manifest = None
    if raw_manifest:
        try:
            manifest = json.loads(raw_manifest)
        except ValueError:
            manifest = None
    manifest = manifest if isinstance(manifest, dict) else None
    glb_rel = str((manifest or {}).get("glb") or "")
    if not glb_rel:
        for rel in (manifest or {}).get("files") or []:
            if isinstance(rel, str) and rel.lower().endswith(".glb"):
                glb_rel = rel
                break
    if glb_rel:
        engine = str((manifest or {}).get("engine") or "blender")
        title = str(scene.get("title") or (manifest or {}).get("title") or "Modello 3D")
        scene = attach_project_asset(folder, glb_rel, title, scene, engine=engine)
    return scene, manifest


def explain_scene(title: str, scene: dict, lang: str = "it") -> str:
    parts = [p for p in (scene.get("parts") or []) if isinstance(p, dict)]
    grouped: dict[str, list[dict]] = {}
    for p in parts:
        grp = str(p.get("group") or ("Componenti" if lang == "it" else "Components"))
        grouped.setdefault(grp, []).append(p)
    lines = []
    for grp, items in list(grouped.items())[:6]:
        highlights = []
        for item in items[:3]:
            label = str(item.get("label") or item.get("name") or "").strip()
            info = str(item.get("info") or "").strip()
            if label and info:
                highlights.append(f"{label} ({info})")
            elif label:
                highlights.append(label)
        if highlights:
            lines.append(f"{grp}: " + "; ".join(highlights))
    summary = " · ".join(lines)
    if lang == "en":
        return (f"I opened «{title}» in interactive exploded anatomy on the display ({len(parts)} parts). "
                f"{summary}. You can tap any part, or say rotate, zoom in, collapse, realistic or blueprint.")
    if lang == "fr":
        return (f"J'ai ouvert «{title}» en vue éclatée interactive sur l'écran ({len(parts)} pièces). "
                f"{summary}. Touchez une pièce ou dites tourner, zoomer, rassembler, réaliste ou plan.")
    if lang == "es":
        return (f"He abierto «{title}» en vista explosionada interactiva en pantalla ({len(parts)} piezas). "
                f"{summary}. Toca cualquier pieza o di girar, acercar, unir, realista o plano.")
    return (f"Ho aperto «{title}» in vista esplosa e anatomica interattiva sullo schermo ({len(parts)} componenti). "
            f"{summary}. Puoi toccare ogni parte o dire ruota, ingrandisci, ricomponi, realistico o blueprint.")
