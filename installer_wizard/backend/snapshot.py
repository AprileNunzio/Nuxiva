import asyncio
import json
import logging
import socket
import threading
import time
from urllib.parse import urlparse

from fastapi import Request
from fastapi.responses import StreamingResponse

import display_events
import stream_delta
from access import NO_CACHE
from config import ADMIN_PORT, NODE, OLLAMA_URL, PUBLIC_PORT, STATE_DIR, VERSION, read_env
from agenti.agency.presence import intent as agency_intent
from agenti.desktop.display_scope import RemoteScope, remote_display_scope, remote_state
from agenti.desktop import ownership
from agenti.brain.brains import brains
from agenti.home_assistant import home
from agenti.music import music
from orchestrator import orch
from pages import ASSET_VERSION, face_options
from state import store
from steps import step_catalog


FACE_KEYS = {"NUXIVA_AVATAR", "NUXIVA_AVATAR_STYLE", "NUXIVA_FACE_COLOR"}
SHARED_MAX_AGE = 1.0
log = logging.getLogger("nuxiva.snapshot")
_reported: dict[str, str] = {}
_shared: dict[bool | str, tuple[int, float, dict, str, int]] = {}
_builds = {"count": 0}
_deltas = {key: stream_delta.DeltaCache() for key in (False, True, "remote", "browser", "signed_in", "recognized")}


def _report(section: str, exc: BaseException) -> None:
    text = f"{type(exc).__name__}: {exc}"
    if _reported.get(section) != text:
        _reported[section] = text
        log.warning("Sezione «%s» dello stato non disponibile: %s", section, text, exc_info=exc)


def _node_faces() -> dict:
    faces = {}
    for nid in node_ids_with(FACE_KEYS):
        token = NODE.set(nid)
        try:
            faces[nid] = face_options()
        finally:
            NODE.reset(token)
    return faces


def node_ids_with(keys: set) -> list[str]:
    path = STATE_DIR / "nodes.json"
    try:
        nodes = json.loads(path.read_text(encoding="utf-8")).get("nodes", {})
    except (OSError, ValueError):
        return []
    return [nid for nid, n in nodes.items() if keys & set(n.get("settings") or {})]


def _satellites() -> list[dict]:
    try:
        from agenti.nodes.registry import registry
        return registry.listing()
    except Exception:
        return []


SERVER_PROBE_TTL = 15.0
_servers_cache: dict = {"at": 0.0, "items": [], "running": False}
_servers_lock = threading.Lock()


def _server_targets() -> list[dict]:
    ollama = urlparse(read_env().get("NUXIVA_OLLAMA_URL") or OLLAMA_URL)
    return [
        {"id": "supervisor", "name": "Supervisore", "role": "Amministrazione", "host": "127.0.0.1", "port": ADMIN_PORT, "protocol": "HTTP/SSE"},
        {"id": "public", "name": "Display kiosk", "role": "Pagina pubblica e schermi", "host": "127.0.0.1", "port": PUBLIC_PORT, "protocol": "HTTP"},
        {"id": "core", "name": "Nuxiva Core", "role": "Assistente e API", "host": "127.0.0.1", "port": 8443, "protocol": "HTTP/WebSocket"},
        {"id": "ollama", "name": "Motore neurale", "role": "Ollama", "host": ollama.hostname or "127.0.0.1", "port": ollama.port or 11434, "protocol": "HTTP"},
        {"id": "qdrant", "name": "Memoria vettoriale", "role": "Qdrant", "host": "127.0.0.1", "port": 6333, "protocol": "HTTP"},
        {"id": "homeassistant", "name": "Home Assistant", "role": "Domotica", "host": "127.0.0.1", "port": 8123, "protocol": "HTTP/WebSocket"},
    ]


def _probe(target: dict) -> dict:
    start = time.perf_counter()
    try:
        with socket.create_connection((target["host"], target["port"]), timeout=0.4):
            latency = round((time.perf_counter() - start) * 1000, 1)
        status = "online"
    except OSError:
        latency, status = None, "offline"
    return {**{k: v for k, v in target.items() if k != "host"}, "status": status, "latency_ms": latency}


def _refresh_servers() -> None:
    try:
        items = [_probe(t) for t in _server_targets()]
    except Exception:
        items = []
    with _servers_lock:
        _servers_cache.update(at=time.time(), items=items, running=False)


def _connected_servers() -> list[dict]:
    with _servers_lock:
        stale = time.time() - _servers_cache["at"] > SERVER_PROBE_TTL
        if stale and not _servers_cache["running"]:
            _servers_cache["running"] = True
            threading.Thread(target=_refresh_servers, name="server-probe", daemon=True).start()
        return list(_servers_cache["items"])


def recognized_audience() -> dict:
    return {**(store.audience or {}), "kind": "authorized", "nucleus_only": False, "remote_viewer": True}


def full_snapshot(admin: bool, recognized: bool = False) -> dict:
    snap = store.snapshot(admin=admin, log_lines=40 if admin else 14)
    snap["catalog"] = step_catalog()
    snap["supervisor_version"] = VERSION
    snap["asset_version"] = ASSET_VERSION
    snap["agency"] = agency_intent.current()
    env = read_env()
    snap["llm_model"] = env.get("NUXIVA_LLM_MODEL", "")
    cfg = brains.config()
    chat, deep = brains.active_now("chat"), brains.active_now("deep")
    last = brains.last.get("model", "")
    snap["brains"] = {"chat": chat["label"] if chat else cfg["chat"][0], "deep": deep["label"] if deep else cfg["deep"][0],
                      "routing": cfg["routing"], "last": brains.describe(last)["label"] if last else ""}
    snap["user_name"] = env.get("NUXIVA_USER_NAME", "")
    snap["face"] = face_options()
    snap["node_faces"] = _node_faces()
    snap["mic_reset"] = getattr(store, "mic_reset", 0)
    try:
        from agenti.nodes import screenshot_bridge
        snap["screenshot"] = screenshot_bridge.latest()
    except OSError as exc:
        _report("screenshot", exc)
        snap["screenshot"] = None
    snap["now_playing"] = music.watcher.current()
    snap["home"] = home.brain.brief()
    snap["selftest"] = getattr(store, "selftest", None)
    from agenti.update_center.progress import tracker as update_tracker
    snap["update_progress"] = update_tracker.public()
    from agenti.update_center.apt_phase.state import phase as apt_phase
    snap["update_system"] = apt_phase.public()
    from agenti.update_center.build_live.tracker import live as build_live
    snap["update_live"] = build_live.public()
    from background import queue
    snap["background"] = queue.snapshot()
    try:
        from agenti.sounds.policy import policy as sound_policy
        snap["sounds"] = sound_policy.state()
    except Exception as exc:
        _report("sounds", exc)
        snap["sounds"] = None
    if admin:
        snap["model_pull"] = getattr(store, "model_pull", None)
        snap["voice_pull"] = getattr(store, "voice_pull", None)
        snap["busy"] = orch.busy
        snap["satellites"] = _satellites()
        snap["connected_servers"] = _connected_servers()
    try:
        from system_api import get_display_settings
        snap["display_settings"] = get_display_settings()
    except Exception as exc:
        _report("display_settings", exc)
    try:
        from agenti.stage import show as stage_show
        from agenti.desktop.screens import screens as screen_roles
        snap["particles"] = stage_show.current()
        snap["screen_roles"] = screen_roles.roles()
    except Exception as exc:
        _report("particles", exc)
        snap["particles"] = None
    if admin:
        return snap
    from agenti.desktop import audience_view, planner_bridge, presence_bridge
    audience = recognized_audience() if recognized else store.audience
    snap["audience"] = audience
    planned = planner_bridge.bridge.apply(snap, audience)
    return audience_view.redact(planned, audience, presence_bridge.show_options())


def _scope_key(admin: bool, remote: RemoteScope) -> bool | str:
    return remote if isinstance(remote, str) else "remote" if remote else admin


def _shared_entry(admin: bool, remote: RemoteScope = False) -> tuple[int, float, dict, str, int]:
    now = time.time()
    version = store.version
    key = _scope_key(admin, remote)
    cached = _shared.get(key)
    if cached and cached[0] == version and now - cached[1] < SHARED_MAX_AGE:
        return cached
    if remote and remote not in ("signed_in", "recognized"):
        from background import queue
        snap = remote_state({**store.snapshot(), "asset_version": ASSET_VERSION}, queue.snapshot(),
                            face_options(), browser=remote == "browser")
    else:
        snap = full_snapshot(admin, recognized=True) if remote in ("recognized", "signed_in") else full_snapshot(admin)
    text = json.dumps(snap, ensure_ascii=False, default=str)
    if cached and cached[3] == text:
        entry = (version, now, cached[2], cached[3], cached[4])
    else:
        _builds["count"] += 1
        entry = (version, now, snap, text, _builds["count"])
    _shared[key] = entry
    return entry


def shared_snapshot(admin: bool, remote: RemoteScope = False) -> tuple[dict, str]:
    entry = _shared_entry(admin, remote)
    return entry[2], entry[3]


def _request_device(request: Request | None) -> str | None:
    if request is None:
        return None
    params = request.query_params if "query_string" in getattr(request, "scope", {}) else {}
    raw = str(params.get("device") or params.get("node") or request.headers.get("x-nuxiva-device") or "").strip()
    if raw and len(raw) <= 64 and all(c.isalnum() or c in "_.:-" for c in raw):
        return raw
    return None


def viewer_entry(admin: bool, remote: RemoteScope = False, request: Request | None = None) -> tuple[dict, str, int]:
    entry = _shared_entry(admin, remote)
    viewer = ownership.of_request(request) if request is not None else None
    device = _request_device(request)
    snap = ownership.lens(entry[2], viewer)
    if device and device != "kiosk":
        snap = {**snap, "agency": agency_intent.for_device(device)}
        snap = ownership.lens(snap, viewer)
    if snap is entry[2]:
        return snap, entry[3], entry[4]
    scope = f"{viewer or ''}|{device or ''}"
    return snap, json.dumps(snap, ensure_ascii=False, default=str), ownership.build_number(entry[4], scope)


def shared_build(admin: bool, remote: RemoteScope = False, request: Request | None = None) -> stream_delta.Build:
    _, text, number = viewer_entry(admin, remote, request)
    return stream_delta.Build(number, text)


def delta_frame(admin: bool, before: stream_delta.Build | None, cursor: int,
                remote: RemoteScope = False, request: Request | None = None) -> tuple[str | None, stream_delta.Build, int]:
    after = shared_build(admin, remote, request)
    pending = [] if remote else display_events.events.since(cursor)
    events = [{"k": e.kind, "p": e.payload} for e in pending]
    text = stream_delta.frame(_deltas[_scope_key(admin, remote)], before, after, events)
    return text, after, pending[-1].seq if pending else cursor


def frame(admin: bool, cursor: int, remote: RemoteScope = False, request: Request | None = None) -> tuple[str, int]:
    snap, text, _ = viewer_entry(admin, remote, request)
    if remote:
        return text, cursor
    pending = display_events.events.since(cursor)
    if not pending:
        return text, cursor
    holo = [e for e in pending if e.kind == "holo_action"]
    if holo:
        text = json.dumps({**snap, "holo_action": holo[-1].payload}, ensure_ascii=False, default=str)
    return text, pending[-1].seq


def sse(admin: bool):
    async def generator(request: Request):
        previous_scope = None
        last_version, last_sent = -1, 0.0
        cursor = display_events.events.cursor()
        while not await request.is_disconnected():
            remote = False if admin else remote_display_scope(request)
            if remote != previous_scope or store.version != last_version or time.time() - last_sent > 10:
                previous_scope = remote
                last_version, last_sent = store.version, time.time()
                text, cursor = frame(admin, cursor, remote, request)
                yield f"data: {text}\n\n"
            await asyncio.sleep(0.5)

    async def endpoint(request: Request):
        return StreamingResponse(generator(request), media_type="text/event-stream",
                                 headers={**NO_CACHE, "X-Accel-Buffering": "no"})
    return endpoint


KEEPALIVE = 10.0


def sse_delta(admin: bool):
    async def generator(request: Request):
        previous_scope = None
        last_version, last_sent, last_built = -1, time.time(), 0.0
        before: stream_delta.Build | None = None
        cursor = display_events.events.cursor()
        while not await request.is_disconnected():
            remote = False if admin else remote_display_scope(request)
            if remote != previous_scope:
                before, previous_scope = None, remote
            now = time.time()
            if store.version != last_version or before is None or now - last_built > KEEPALIVE:
                last_version, last_built = store.version, now
                text, before, cursor = delta_frame(admin, before, cursor, remote, request)
                if text is not None:
                    last_sent = now
                    yield f"data: {text}\n\n"
            if now - last_sent > KEEPALIVE:
                last_sent = now
                yield 'data: {"t":"ping"}\n\n'
            await asyncio.sleep(0.25)

    async def endpoint(request: Request):
        return StreamingResponse(generator(request), media_type="text/event-stream",
                                 headers={**NO_CACHE, "X-Accel-Buffering": "no"})
    return endpoint
