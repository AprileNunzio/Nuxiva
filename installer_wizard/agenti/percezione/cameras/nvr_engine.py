import asyncio
import json
import os
import shutil
import subprocess
import threading
import time
from pathlib import Path

from config import STATE_DIR

from agenti.cameras import options
from agenti.cameras.cameras import cameras

NATIVE = Path(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native")) / "bin"
HWSCAN = NATIVE / "nuxiva-cam-hwscan"
DAEMON = NATIVE / "nuxiva-nvrd"
ARGO = NATIVE / "nuxiva-argo"
ROOT = STATE_DIR / "nvrd"
CONFIG = ROOT / "config.json"
STATUS = ROOT / "status.json"
SEGMENT_SECONDS = 60
HARDWARE_TTL = 300.0
STATUS_MAX_AGE = 30.0
NETWORK_KINDS = ("rtsp", "rtsps", "onvif", "hikvision")

EVENTS_KEEP_S = 48 * 3600
EVENTS_CAP = 500
EVENT_DAYS = (7, 14, 30, 90)
_hardware = {"at": 0.0, "value": {}}
_events_lock = threading.Lock()


def enabled() -> bool:
    return os.environ.get("NUXIVA_NVRD", "0") == "1" and DAEMON.exists()


def hardware(force: bool = False) -> dict:
    now = time.monotonic()
    if not force and _hardware["value"] and now - _hardware["at"] < HARDWARE_TTL:
        return _hardware["value"]
    paths = json.dumps([str(STATE_DIR), str(ROOT)])
    try:
        out = subprocess.run([str(HWSCAN)], input=paths, capture_output=True, text=True, timeout=15, check=False)
        value = json.loads(out.stdout) if out.returncode == 0 else {}
    except (OSError, ValueError, subprocess.SubprocessError):
        value = {}
    if not isinstance(value, dict) or "plan" not in value:
        value = {"error": "cam.hwscan.unavailable"}
    _hardware.update(at=now, value=value)
    return value


def event_days() -> int:
    try:
        value = int(os.environ.get("NUXIVA_NVRD_EVENT_DAYS", "30"))
    except ValueError:
        return 30
    return value if value in EVENT_DAYS else 30


def quota_bytes() -> int:
    free = int(hardware().get("plan", {}).get("storage_free_mb", 0))
    percent = max(1, min(95, int(os.environ.get("NUXIVA_NVRD_QUOTA_PERCENT", "50"))))
    return free * 1024 * 1024 * percent // 100


def masks_for(camera_id: str) -> list[list[int]]:
    rects = options.get(f"c-{camera_id}").get("privacy_masks", [])
    return [[round(v * 1000) for v in rect] for rect in rects][:options.MAX_MASKS]


def audio_allowed(cam: dict) -> bool:
    try:
        from agenti.nvr.privacy import camera_audio
        from agenti.nvr.service import nvr
        return bool(camera_audio(cam, nvr.settings).get("allowed"))
    except (ImportError, AttributeError, KeyError, ValueError):
        return False


def continuous_ms(cam: dict) -> int:
    opts = options.get(f"c-{cam['id']}")
    minutes = int(cam.get("retention_min", 15)) if opts.get("record_mode") == "continuous" else int(opts.get("buffer_min", 120))
    return max(1, minutes) * 60_000


def note_event(entry: dict) -> None:
    source = str(entry.get("source") or "")
    if not source.startswith("c-"):
        return
    camera = source[2:]
    now = time.time()
    path = ROOT / "events.json"
    with _events_lock:
        try:
            data = json.loads(path.read_text()) if path.exists() else {}
        except (OSError, ValueError):
            data = {}
        if not isinstance(data, dict):
            data = {}
        floor = int((now - EVENTS_KEEP_S) * 1000)
        times = [t for t in data.get(camera, []) if isinstance(t, int) and t >= floor]
        times.append(int(float(entry.get("at", now)) * 1000))
        data[camera] = times[-EVENTS_CAP:]
        try:
            ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
            tmp = path.with_suffix(".tmp")
            fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
            with os.fdopen(fd, "w") as handle:
                handle.write(json.dumps(data))
            os.replace(tmp, path)
        except OSError:
            return


def camera_rows() -> list[dict]:
    return [
        {"camera": c["id"], "uri": c["url"], "audio": audio_allowed(c), "masks": masks_for(c["id"]), "continuous_ms": continuous_ms(c)}
        for c in cameras.items.values()
        if cameras._recording(c) and c.get("kind") in NETWORK_KINDS and str(c.get("url", "")).lower().startswith(("rtsp://", "rtsps://"))
    ]


def render_config() -> dict:
    retention = max((int(c.get("retention_min", 15)) for c in cameras.items.values()), default=15)
    return {
        "root": str(ROOT / "segments"),
        "status": str(STATUS),
        "ffmpeg": shutil.which("ffmpeg") or "/usr/bin/ffmpeg",
        "segment_s": SEGMENT_SECONDS,
        "key_file": str(ensure_key()),
        "events_file": str(ROOT / "events.json"),
        "event_ms": event_days() * 86_400_000,
        "quota_bytes": quota_bytes(),
        "continuous_ms": retention * 60_000,
        "cameras": camera_rows(),
    }


def ensure_key() -> Path:
    ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    key = ROOT / "vault.key"
    if not key.exists():
        fd = os.open(key, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "wb") as handle:
            handle.write(os.urandom(32))
    return key


def write_config() -> dict:
    ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    config = render_config()
    tmp = CONFIG.with_suffix(".tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as handle:
        handle.write(json.dumps(config))
    os.replace(tmp, CONFIG)
    return config


def status() -> dict:
    try:
        data = json.loads(STATUS.read_text())
    except (OSError, ValueError):
        return {"running": False, "cameras": {}}
    fresh = time.time() * 1000 - float(data.get("updated_ms", 0)) < STATUS_MAX_AGE * 1000
    return {"running": fresh, "cameras": data.get("cameras", {}), "evicted": data.get("evicted", 0), "kept_bytes": data.get("kept_bytes", 0)}


def overview() -> dict:
    rows = []
    state = status()
    for c in cameras.items.values():
        rows.append({"id": c["id"], "name": c["name"], "recording": bool(cameras._recording(c)),
                     "engine": state["cameras"].get(c["id"], {}).get("state", "idle")})
    return {"engine": "nvrd" if enabled() else "legacy", "running": state["running"], "hardware": hardware(), "cameras": rows}


async def supervise() -> None:
    proc = None
    argo = None
    while True:
        try:
            if enabled():
                write_config()
                if proc is None or proc.returncode is not None:
                    proc = await asyncio.create_subprocess_exec(str(DAEMON), "--config", str(CONFIG), stdin=asyncio.subprocess.DEVNULL,
                                                                stdout=asyncio.subprocess.DEVNULL, stderr=asyncio.subprocess.DEVNULL)
                if ARGO.exists() and (argo is None or argo.returncode is not None):
                    argo = await asyncio.create_subprocess_exec(str(ARGO), "--config", str(CONFIG), "--state", str(ROOT / "argo"),
                                                                stdin=asyncio.subprocess.DEVNULL, stdout=asyncio.subprocess.DEVNULL,
                                                                stderr=asyncio.subprocess.DEVNULL)
            else:
                for running in (proc, argo):
                    if running is not None and running.returncode is None:
                        running.terminate()
                proc = argo = None
        except OSError:
            proc = argo = None
        await asyncio.sleep(15)
