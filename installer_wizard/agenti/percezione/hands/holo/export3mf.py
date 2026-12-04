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


FEATURES = {"3mf": "holo_export_3mf", "step": "holo_export_step"}


def _name(title: str, kind: str = "3mf") -> str:
    from agenti.shares import archive
    return archive.dated(f"{archive.clean(title, 'prototipo')}.{kind}", "prototipo")


def build(scene: dict, extent_mm: float, include_hypothesis: bool = False, kind: str = "3mf") -> tuple[bytes, dict]:
    if not isinstance(scene, dict):
        raise ValueError("holo_bad_json")
    if not 0 < extent_mm <= MAX_EXTENT_MM:
        raise ValueError("holo_bad_model")
    if kind not in FEATURES:
        raise ValueError("holo_bad_format")
    engine = native_module.feature(FEATURES[kind])
    if engine is None:
        raise RuntimeError("holo_native_missing")
    data, report = engine(json.dumps(scene, ensure_ascii=False, separators=(",", ":")), extent_mm, include_hypothesis)
    return bytes(data), json.loads(report)


def save(data: bytes, title: str = "", kind: str = "3mf") -> Path:
    from agenti.shares import archive
    folder = _folder()
    target = archive.unique(folder, _name(title, kind))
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
