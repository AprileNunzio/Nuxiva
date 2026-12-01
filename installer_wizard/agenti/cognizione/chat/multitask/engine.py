import json
import os
import secrets
import threading
from pathlib import Path

import native_core
from config import ETC_DIR, STATE_DIR, env_get
from sealed import write_private

ROOT = Path(STATE_DIR) / "multitask"
LEXICON = ROOT / "lexicon.json"
CONFIG = ROOT / "config.json"
KEY = Path(ETC_DIR) / "multitask.key"
MAX_FILE = 512 * 1024
SYMBOLS = ("multitask_assess", "multitask_validate", "multitask_enumerated", "multitask_learn")
_lock = threading.Lock()


def enabled() -> bool:
    if env_get("NUXIVA_MULTITASK", "").strip().lower() == "off":
        return False
    if any(native_core.symbol(name) is None for name in SYMBOLS):
        native_core.python_fallback("multitasking")
        return False
    return True


def _read(path: Path) -> str:
    if not path.exists():
        return ""
    if path.stat().st_size > MAX_FILE:
        raise ValueError(f"multitask.{path.stem}.too_large")
    return path.read_text(encoding="utf-8")


def key_hex() -> str:
    if KEY.exists():
        data = KEY.read_bytes()
        if len(data) != 32:
            raise ValueError("multitask.key")
        return data.hex()
    data = secrets.token_bytes(32)
    KEY.parent.mkdir(parents=True, exist_ok=True)
    descriptor = os.open(KEY, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(descriptor, "wb") as handle:
        handle.write(data)
    return data.hex()


def assess(text: str, lang: str) -> dict:
    return json.loads(native_core.symbol("multitask_assess")(text, lang, _read(LEXICON), key_hex(), _read(CONFIG)))


def validate(text: str, proposal: dict) -> dict:
    raw = json.dumps(proposal, ensure_ascii=False)
    return json.loads(native_core.symbol("multitask_validate")(text, raw, _read(CONFIG)))


def enumerated(text: str) -> dict:
    return json.loads(native_core.symbol("multitask_enumerated")(text, _read(CONFIG)))


def learn(text: str, lang: str, gaps: list[str] | None) -> None:
    learner = native_core.symbol("multitask_learn")
    raw_gaps = json.dumps(gaps, ensure_ascii=False) if gaps is not None else None
    with _lock:
        updated = learner(_read(LEXICON), key_hex(), lang, text, raw_gaps, _read(CONFIG))
        ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
        write_private(LEXICON, updated.encode("utf-8"))
