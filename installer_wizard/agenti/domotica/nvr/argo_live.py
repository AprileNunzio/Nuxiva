import asyncio
import re
import time

from fastapi import APIRouter, Depends, HTTPException
from fastapi.responses import Response

from access import require_admin

from agenti.nvr import argo

routes = APIRouter()

CAMERA = re.compile(r"^[A-Za-z0-9_-]{1,64}$")
FILE = re.compile(r"^(index\.m3u8|s\d{5}\.ts)$")
MAX_STREAMS = 4
IDLE_S = 30.0
READY_S = 12.0
MAX_SEGMENT = 16 * 1024 * 1024
MIME = {"m3u8": "application/vnd.apple.mpegurl", "ts": "video/mp2t"}

_procs: dict[str, asyncio.subprocess.Process] = {}
_seen: dict[str, float] = {}
_lock = asyncio.Lock()


def _paths():
    from agenti.cameras import nvr_engine
    return nvr_engine.CONFIG, nvr_engine.ROOT / "argo"


async def _spawn(camera: str) -> None:
    config, state = _paths()
    _procs[camera] = await asyncio.create_subprocess_exec(
        argo.NATIVE, "live", "--config", str(config), "--state", str(state), camera,
        stdin=asyncio.subprocess.DEVNULL, stdout=asyncio.subprocess.DEVNULL, stderr=asyncio.subprocess.DEVNULL)


async def _stop(camera: str) -> None:
    proc = _procs.pop(camera, None)
    _seen.pop(camera, None)
    if proc is not None and proc.returncode is None:
        proc.terminate()
        try:
            await asyncio.wait_for(proc.wait(), 5)
        except asyncio.TimeoutError:
            proc.kill()


async def ensure(camera: str) -> None:
    async with _lock:
        proc = _procs.get(camera)
        if proc is not None and proc.returncode is None:
            return
        _procs.pop(camera, None)
        live = [c for c, p in _procs.items() if p.returncode is None]
        if len(live) >= MAX_STREAMS:
            raise HTTPException(429, "nvr.live.too_many")
        await _spawn(camera)


async def reap_loop() -> None:
    while True:
        await asyncio.sleep(IDLE_S / 3)
        now = time.monotonic()
        for camera in [c for c, t in list(_seen.items()) if now - t > IDLE_S]:
            await _stop(camera)


async def shutdown() -> None:
    for camera in list(_procs):
        await _stop(camera)


def read_file(camera: str, name: str) -> bytes | None:
    _, state = _paths()
    path = state / "live" / camera / name
    try:
        if path.stat().st_size > MAX_SEGMENT:
            return None
        return path.read_bytes()
    except OSError:
        return None


@routes.get("/api/nvr/v2/live/{camera}/{name}")
async def live_file(camera: str, name: str, _: str = Depends(require_admin)):
    if not CAMERA.fullmatch(camera) or not FILE.fullmatch(name) or not argo.available():
        raise HTTPException(404, "nvr.live.not_found")
    _seen[camera] = time.monotonic()
    if name == "index.m3u8":
        await ensure(camera)
    deadline = time.monotonic() + (READY_S if name == "index.m3u8" else 0)
    while True:
        data = await asyncio.to_thread(read_file, camera, name)
        if data is not None and (name != "index.m3u8" or b".ts" in data):
            break
        if time.monotonic() >= deadline:
            raise HTTPException(404, "nvr.live.not_ready")
        await asyncio.sleep(0.5)
    return Response(data, media_type=MIME[name.rsplit(".", 1)[1]],
                    headers={"Cache-Control": "no-store", "X-Content-Type-Options": "nosniff"})
