import os
import secrets
from pathlib import Path

from config import STATE_DIR


def key_path() -> Path:
    override = os.environ.get("NUXIVA_SOLAR_LINK_KEY")
    return Path(override) if override else STATE_DIR / "solar_link" / "link.key"


def load_key(path: Path | None = None) -> bytes:
    target = path or key_path()
    if not target.exists():
        target.parent.mkdir(parents=True, exist_ok=True)
        descriptor = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o640)
        with os.fdopen(descriptor, "w", encoding="ascii") as handle:
            handle.write(secrets.token_hex(32) + "\n")
    key = bytes.fromhex(target.read_text(encoding="ascii").strip())
    if len(key) != 32:
        raise ValueError("solar_link_key_invalid")
    return key
