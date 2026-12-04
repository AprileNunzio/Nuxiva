import json
import os
import re
import tempfile
from pathlib import Path

ID = re.compile(r"[a-z0-9][a-z0-9_-]{0,63}")
MAX_BYTES = 2_000_000


def _folder() -> Path:
    from config import STATE_DIR
    folder = Path(STATE_DIR) / "riunioni"
    folder.mkdir(parents=True, exist_ok=True)
    os.chmod(folder, 0o700)
    return folder


def save(meeting_id: str, report: dict) -> Path:
    if not ID.fullmatch(meeting_id):
        raise ValueError("meeting_bad_id")
    raw = json.dumps(report, ensure_ascii=False, separators=(",", ":")).encode()
    if len(raw) > MAX_BYTES:
        raise ValueError("meeting_too_large")
    folder = _folder()
    handle, temp = tempfile.mkstemp(dir=folder, prefix=".tmp-")
    try:
        with os.fdopen(handle, "wb") as out:
            out.write(raw)
            out.flush()
            os.fsync(out.fileno())
        os.chmod(temp, 0o600)
        target = folder / f"{meeting_id}.json"
        os.replace(temp, target)
    except OSError:
        Path(temp).unlink(missing_ok=True)
        raise
    return target


def load(meeting_id: str) -> dict:
    if not ID.fullmatch(meeting_id):
        raise ValueError("meeting_bad_id")
    path = _folder() / f"{meeting_id}.json"
    if not path.is_file() or path.is_symlink():
        raise LookupError(meeting_id)
    return json.loads(path.read_text(encoding="utf-8"))


def recent(limit: int = 20) -> list[str]:
    files = sorted((p for p in _folder().glob("*.json") if p.is_file() and not p.is_symlink()), key=lambda p: p.stat().st_mtime, reverse=True)
    return [p.stem for p in files[:limit]]
