import json
import os
import re
import time
from pathlib import Path

MAGIC = b"NSRP1\n"
MAX_BYTES = 64 * 1024 * 1024 + 8192
INBOX_LIMIT = 4
NAME_RE = re.compile(r"[0-9]{10,}-[0-9a-f]{8}\.nsrp")


def state_directory() -> Path:
    return Path(os.environ.get("NUXIVA_SOLAR_UPDATE_STATE", "/var/lib/nuxiva-solar-update"))


def valid_package(data: bytes) -> bool:
    return data.startswith(MAGIC) and 0 < len(data) <= MAX_BYTES


def submit(data: bytes) -> str:
    if not valid_package(data):
        raise ValueError("pacchetto_non_valido")
    inbox = state_directory() / "inbox"
    inbox.mkdir(parents=True, exist_ok=True, mode=0o700)
    if len(list(inbox.glob("*.nsrp"))) >= INBOX_LIMIT:
        raise ValueError("coda_piena")
    name = f"{int(time.time()):010d}-{os.urandom(4).hex()}.nsrp"
    temp = inbox / (name + ".part")
    temp.write_bytes(data)
    os.chmod(temp, 0o600)
    final = inbox / name
    temp.replace(final)
    return name


def status() -> dict:
    base = state_directory()
    try:
        current = json.loads((base / "status.json").read_text())
    except (OSError, ValueError):
        current = None
    pending = sorted(p.name for p in (base / "inbox").glob("*.nsrp")) if (base / "inbox").is_dir() else []
    return {"last": current, "pending": pending}
