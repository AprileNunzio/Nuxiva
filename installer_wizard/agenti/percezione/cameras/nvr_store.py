import re
import subprocess

from agenti.cameras import nvr_engine

ID_RE = re.compile(r"^[A-Za-z0-9_-]{1,64}$")
OPEN_TIMEOUT = 30


def valid(value: str) -> bool:
    return bool(ID_RE.fullmatch(value or ""))


def segments(camera: str) -> list[dict]:
    if not valid(camera):
        return []
    folder = nvr_engine.ROOT / "segments" / camera
    if not folder.is_dir():
        return []
    rows = []
    for path in sorted(folder.glob("*.nvx")):
        if path.is_symlink() or not valid(path.stem):
            continue
        rows.append({"id": path.stem, "bytes": path.stat().st_size, "sealed": True})
    return rows


def open_segment(camera: str, segment: str) -> bytes | None:
    if not (valid(camera) and valid(segment)) or not nvr_engine.DAEMON.exists():
        return None
    try:
        out = subprocess.run(
            [str(nvr_engine.DAEMON), "open", "--config", str(nvr_engine.CONFIG), camera, segment],
            capture_output=True, timeout=OPEN_TIMEOUT, check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    return out.stdout if out.returncode == 0 and out.stdout else None
