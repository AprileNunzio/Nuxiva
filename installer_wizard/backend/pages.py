import json
import re
from html import escape
import time
from pathlib import Path

import httpx
from fastapi import APIRouter, FastAPI, HTTPException
from fastapi.responses import FileResponse, Response
from fastapi.staticfiles import StaticFiles

from access import NO_CACHE
from config import AGENTS_DIR, NUXIVA_DIR, STATE_DIR, UI_LANGUAGES, VERSION, WEB_DIR, read_env

VENDOR_DIR = STATE_DIR / "vendor"
VENDOR = {
    "three.min.js": "https://cdn.jsdelivr.net/npm/three@0.128.0/build/three.min.js",
    "OrbitControls.js": "https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/controls/OrbitControls.js",
    "GLTFLoader.js": "https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/loaders/GLTFLoader.js",
    **{f"{n}.js": f"https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/loaders/{n}.js"
       for n in ("OBJLoader", "MTLLoader", "STLLoader", "PLYLoader", "FBXLoader", "ColladaLoader", "3MFLoader",
                 "AMFLoader", "TDSLoader", "VRMLLoader")},
    **{f"{n}.js": f"https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/{d}/{n}.js"
       for d, n in (("libs", "fflate.min"), ("libs", "chevrotain.min"), ("curves", "NURBSCurve"), ("curves", "NURBSUtils"))},
    "RoomEnvironment.js": "https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/environments/RoomEnvironment.js",
    **{f"{n}.js": f"https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/{d}/{n}.js"
       for d, n in (("postprocessing", "EffectComposer"), ("postprocessing", "RenderPass"), ("postprocessing", "ShaderPass"),
                    ("postprocessing", "UnrealBloomPass"), ("shaders", "CopyShader"), ("shaders", "LuminosityHighPassShader"),
                    ("shaders", "GammaCorrectionShader"))},
    "Michelle.glb": "https://raw.githubusercontent.com/mrdoob/three.js/r170/examples/models/gltf/Michelle.glb",
    "Xbot.glb": "https://raw.githubusercontent.com/mrdoob/three.js/r170/examples/models/gltf/Xbot.glb",
    "occt-import-js.js": "https://cdn.jsdelivr.net/npm/occt-import-js@0.0.22/dist/occt-import-js.js",
    "occt-import-js.wasm": "https://cdn.jsdelivr.net/npm/occt-import-js@0.0.22/dist/occt-import-js.wasm",
    "qrcode.js": "https://cdn.jsdelivr.net/npm/qrcode-generator@1.4.4/qrcode.js",
    "hls.min.js": "https://cdn.jsdelivr.net/npm/hls.js@1.5.17/dist/hls.min.js",
    "mpegts.js": "https://cdn.jsdelivr.net/npm/mpegts.js@1.7.3/dist/mpegts.js",
    "dash.all.min.js": "https://cdn.jsdelivr.net/npm/dashjs@4.7.4/dist/dash.all.min.js",
    "vision_bundle.mjs": "https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@0.10.14/vision_bundle.mjs",
    "vision_wasm_internal.js": "https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@0.10.14/wasm/vision_wasm_internal.js",
    "vision_wasm_internal.wasm": "https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@0.10.14/wasm/vision_wasm_internal.wasm",
    "leaflet.js": "https://cdn.jsdelivr.net/npm/leaflet@1.9.4/dist/leaflet.js",
    "leaflet.css": "https://cdn.jsdelivr.net/npm/leaflet@1.9.4/dist/leaflet.css",
    "hand_landmarker.task": "https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task",
}
ADMIN_ASSET_RE = re.compile(r"^admin(-[a-z]{2,20})?\.(js|css)$")
ADMIN_TYPES = {"js": "application/javascript", "css": "text/css"}
_COLOR_RE = re.compile(r"^#[0-9a-fA-F]{6}$")
_ASSET_RE = re.compile(r'((?:src|href)="/(?:static|vendor|features)/[^"?]+)"')


def _asset_version() -> str:
    try:
        head = (NUXIVA_DIR / ".git" / "HEAD").read_text().strip()
        if head.startswith("ref:"):
            head = (NUXIVA_DIR / ".git" / head[5:]).read_text().strip()
        return head[:10]
    except OSError:
        return str(int(time.time()))


ASSET_VERSION = _asset_version()


def face_options() -> dict:
    env = read_env()

    def color(key, default):
        value = env.get(key, "")
        return value if _COLOR_RE.match(value) else default

    def choice(key, options, default):
        value = env.get(key, default)
        return value if value in options else default

    hands = choice("NUXIVA_HANDS", ("auto", "1", "0"), "auto")
    style = choice("NUXIVA_AVATAR_STYLE", ("character", "hologram"), "character")

    from agenti.avatars.store import active_model_url
    custom_model = active_model_url()
    default_model = "/vendor/Michelle.glb" if style == "character" else "/static/shared/models/head.glb"
    model_url = custom_model or default_model

    return {"avatar": choice("NUXIVA_AVATAR", ("auto", "full", "light"), "auto"),
            "style": style, "color": color("NUXIVA_FACE_COLOR", "#29e0ff"),
            "model": model_url,
            "custom_model": custom_model,
            "hands": "0" if env.get("NUXIVA_VISION", "1") == "0" else hands,
            "hands_fps": int(choice("NUXIVA_HANDS_FPS", ("10", "20", "30"), "20")),
            "hands_count": int(choice("NUXIVA_HANDS_COUNT", ("1", "2"), "2")),
            "hands_max_ms": int(choice("NUXIVA_HANDS_MAX_MS", ("30", "50", "90"), "50")),
            "holo_style": choice("NUXIVA_HOLO_STYLE", ("auto", "solid", "hologram", "blueprint"), "auto")}


def _assets(folder: Path, ext: str) -> list[str]:
    names = [p.name for p in folder.glob(f"admin*.{ext}") if ADMIN_ASSET_RE.match(p.name)]
    return sorted(names, key=lambda n: (n != f"admin.{ext}", n))


def _system_packages() -> list[Path]:
    from agenti._registry import AgentRegistry, root
    scope = AgentRegistry(lambda: [root(AGENTS_DIR, "system", "categorized")], native=False)
    return scope.package_dirs()


def _package(fid: str, user: bool = False) -> Path | None:
    from agenti._registry import registry
    found = registry.locate_package(fid)
    if found is None or (not user and found.is_relative_to(STATE_DIR)):
        return None
    return found


def admin_parts() -> dict[str, str]:
    parts = {"feature-styles": [], "feature-tabs": [], "feature-scripts": []}
    for folder in _system_packages():
        for css in _assets(folder, "css"):
            parts["feature-styles"].append(f'<link rel="stylesheet" href="/features/{folder.name}/{css}">')
        if (folder / "admin.html").exists():
            parts["feature-tabs"].append((folder / "admin.html").read_text(encoding="utf-8"))
        for js in _assets(folder, "js"):
            parts["feature-scripts"].append(f'<script src="/features/{folder.name}/{js}"></script>')
    return {k: "\n".join(v) for k, v in parts.items()}


def ui_language() -> str:
    value = read_env().get("NUXIVA_UI_LANG", "")
    return value if value in UI_LANGUAGES else ""


def render(html: str, lang: str = "") -> Response:
    from identity import assistant_name

    name = assistant_name()
    assistant_json = json.dumps({"name": name}).replace("<", "\\u003c")
    target_lang = lang or ui_language()
    scope_match = re.search(r'data-i18n-scope="([^"]+)"', html)
    bundle_json = "null"
    if scope_match:
        try:
            from agenti.locale.colocated.api import resolver, ALLOWED_LANGUAGES
            from agenti.locale.colocated.domain import Scope, Locale
            res = resolver.resolve(Scope.parse(scope_match.group(1)), Locale.parse(target_lang, ALLOWED_LANGUAGES))
            bundle_json = json.dumps(res.to_payload(), ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
        except Exception:
            bundle_json = "null"
    html = html.replace("{{assistant}}", escape(name))
    html = html.replace("{{version}}", escape(VERSION)).replace("{{VERSION}}", escape(VERSION))
    html = html.replace("</head>", f"<script>window.NUXIVA_VERSION = {json.dumps(VERSION)}; "
                                   f"window.NUXIVA_ASSISTANT = {assistant_json}; "
                                   f"window.NUXIVA_FACE = {json.dumps(face_options())}; "
                                   f"window.NUXIVA_ASSET_V = {json.dumps(ASSET_VERSION)}; "
                                   f"window.NUXIVA_UI_LANG = {json.dumps(target_lang)}; "
                                   f"window.NUXIVA_I18N_BUNDLE = {bundle_json};</script>\n"
                                   '<script src="/static/shared/translate.js"></script>\n'
                                   '<script src="/static/shared/page_text.js"></script>\n'
                                   '<script type="module" src="/static/shared/i18n/runtime.js"></script>\n</head>', 1)
    html = _ASSET_RE.sub(lambda m: f'{m.group(1)}?v={ASSET_VERSION}"', html)
    return Response(html, media_type="text/html", headers=NO_CACHE)


def page(name: str, lang: str = "") -> Response:
    html = (WEB_DIR / name).read_text(encoding="utf-8")
    if "<nuxiva-slot" in html:
        for key, value in admin_parts().items():
            html = html.replace(f'<nuxiva-slot name="{key}"></nuxiva-slot>', value)
    return render(html, lang)


class FreshStatic(StaticFiles):

    async def get_response(self, path, scope):
        response = await super().get_response(path, scope)
        response.headers["Cache-Control"] = "no-cache"
        return response


def mount_static(app: FastAPI, *components: str) -> None:
    for component in components:
        comp_dir = WEB_DIR / component
        if comp_dir.exists():
            app.mount(f"/static/{component}", FreshStatic(directory=comp_dir), name=f"static-{component}")


public_routes = APIRouter()
admin_routes = APIRouter()


@admin_routes.get("/vendor/{name}")
@public_routes.get("/vendor/{name}")
async def vendor(name: str):
    if name not in VENDOR:
        raise HTTPException(404, "Risorsa sconosciuta")
    path = VENDOR_DIR / name
    if not path.exists():
        try:
            async with httpx.AsyncClient(timeout=180, follow_redirects=True) as client:
                r = await client.get(VENDOR[name])
                r.raise_for_status()
            VENDOR_DIR.mkdir(parents=True, exist_ok=True)
            tmp = path.with_suffix(".part")
            tmp.write_bytes(r.content)
            tmp.replace(path)
        except httpx.HTTPError:
            raise HTTPException(502, "Risorsa non disponibile")
    media = ("model/gltf-binary" if name.endswith(".glb") else "image/jpeg" if name.endswith(".jpg")
             else "application/wasm" if name.endswith(".wasm") else "application/octet-stream" if name.endswith(".task")
             else "text/css" if name.endswith(".css")
             else "application/javascript")
    return FileResponse(path, media_type=media, headers={"Cache-Control": "public, max-age=604800"})


@admin_routes.get("/features/{fid}/{name}")
async def feature_asset(fid: str, name: str):
    match = ADMIN_ASSET_RE.match(name)
    folder = _package(fid) if fid.isidentifier() else None
    path = folder / name if folder is not None else None
    if not match or path is None or not path.is_file():
        raise HTTPException(404, "Risorsa sconosciuta")
    return FileResponse(path, media_type=ADMIN_TYPES[match.group(2)], headers={"Cache-Control": "no-cache"})


def _find_feature_lang(fid: str, lang: str) -> Path | None:
    folder = _package(fid, user=True)
    if folder is None:
        return None
    for name in (lang, "it"):
        p = folder / "language" / f"{name}.json"
        if p.is_file():
            return p
    return None


def _discover_all_languages() -> list[str]:
    langs = set()
    from agenti._registry import registry
    for base in registry.bases():
        if base.exists():
            for p in base.rglob("*.json"):
                if p.parent.name == "language":
                    langs.add(p.stem)
    admin_lang_dir = WEB_DIR / "admin" / "language"
    if admin_lang_dir.exists():
        for p in admin_lang_dir.glob("*.json"):
            langs.add(p.stem)
    return sorted(langs) if langs else ["it", "en"]


@admin_routes.get("/i18n/languages")
@public_routes.get("/i18n/languages")
async def list_i18n_languages():
    found = _discover_all_languages()
    return {"languages": found + [code for code in UI_LANGUAGES if code not in found], "default": "it",
            "names": UI_LANGUAGES}


@admin_routes.get("/features/{fid}/language/{lang}.json")
@public_routes.get("/features/{fid}/language/{lang}.json")
async def feature_language(fid: str, lang: str):
    if not fid.isidentifier() or not lang.isalnum() or len(lang) > 10:
        raise HTTPException(400, "Richiesta non valida")
    path = _find_feature_lang(fid, lang)
    if not path:
        raise HTTPException(404, "Risorsa sconosciuta")
    return FileResponse(path, media_type="application/json", headers={"Cache-Control": "no-cache"})


@admin_routes.get("/static/{fid}/language/{lang}.json")
@public_routes.get("/static/{fid}/language/{lang}.json")
async def feature_language_static(fid: str, lang: str):
    if not fid.isidentifier() or not lang.isalnum() or len(lang) > 10:
        raise HTTPException(400, "Richiesta non valida")
    path = _find_feature_lang(fid, lang)
    if not path:
        raise HTTPException(404, "Risorsa sconosciuta")
    return FileResponse(path, media_type="application/json", headers={"Cache-Control": "no-cache"})
