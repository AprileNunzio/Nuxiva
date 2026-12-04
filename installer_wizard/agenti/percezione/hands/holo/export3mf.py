import json
import os
import tempfile
from pathlib import Path

import native_module

MAX_EXTENT_MM = 1000.0


def _folder() -> Path:
    if os.environ.get("NUXIVA_SHARES", "1") != "0":
        from agenti.shares import archive
        return archive.folder("modelli3d")
    from config import STATE_DIR
    folder = Path(STATE_DIR) / "prototipi"
    folder.mkdir(parents=True, exist_ok=True)
    os.chmod(folder, 0o700)
    return folder


def _name(title: str) -> str:
    from agenti.shares import archive
    return archive.dated(f"{archive.clean(title, 'prototipo')}.3mf", "prototipo")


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


def save(data: bytes, title: str = "") -> Path:
    from agenti.shares import archive
    folder = _folder()
    target = archive.unique(folder, _name(title))
    handle, temp = tempfile.mkstemp(dir=folder, prefix=".tmp-")
    try:
        with os.fdopen(handle, "wb") as out:
            out.write(data)
            out.flush()
            os.fsync(out.fileno())
        os.chmod(temp, 0o644)
        os.replace(temp, target)
    except OSError:
        Path(temp).unlink(missing_ok=True)
        raise
    return target
