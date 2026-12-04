import json
import os
import re
import secrets
import tempfile
from pathlib import Path

import native_module

MAX_EXTENT_MM = 1000.0
ID = re.compile(r"[a-z0-9]{8,32}")


def _folder() -> Path:
    from config import STATE_DIR
    folder = Path(STATE_DIR) / "prototipi"
    folder.mkdir(parents=True, exist_ok=True)
    os.chmod(folder, 0o700)
    return folder


def build(scene: dict, extent_mm: float, include_hypothesis: bool = False) -> tuple[bytes, dict]:
    if not isinstance(scene, dict):
        raise ValueError("holo_bad_json")
    if not 0 < extent_mm <= MAX_EXTENT_MM:
        raise ValueError("holo_bad_model")
    engine = native_module.feature("holo_export_3mf")
    if engine is None:
        raise RuntimeError("holo_native_missing")
    data, report = engine(json.dumps(scene, ensure_ascii=False, separators=(",", ":")), extent_mm, include_hypothesis)
    return bytes(data), json.loads(report)


def save(data: bytes) -> tuple[str, Path]:
    ident = secrets.token_hex(8)
    folder = _folder()
    handle, temp = tempfile.mkstemp(dir=folder, prefix=".tmp-")
    try:
        with os.fdopen(handle, "wb") as out:
            out.write(data)
            out.flush()
            os.fsync(out.fileno())
        os.chmod(temp, 0o600)
        target = folder / f"{ident}.3mf"
        os.replace(temp, target)
    except OSError:
        Path(temp).unlink(missing_ok=True)
        raise
    return ident, target


def path_of(ident: str) -> Path:
    if not ID.fullmatch(ident):
        raise ValueError("holo_bad_id")
    target = _folder() / f"{ident}.3mf"
    if not target.is_file() or target.is_symlink():
        raise LookupError(ident)
    return target
