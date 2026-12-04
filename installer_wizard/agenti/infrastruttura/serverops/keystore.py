import os
import threading
import time
from pathlib import Path

import native_core
from config import ETC_DIR, STATE_DIR
from sealed import write_private

ROOT = Path(STATE_DIR) / "serverops"
KEY = Path(ETC_DIR) / "serverops.key"
VAULT_FILE = ROOT / "vault.sealed"
PINS_FILE = ROOT / "pins.sealed"
MAX_FILE = 4 * 1024 * 1024
KEY_LEN = 32
SYMBOLS = ("RustRemoteVault", "remote_random_key", "remote_redact")


class Unavailable(RuntimeError):
    pass


def now_ms() -> int:
    return int(time.time() * 1000)


def available() -> bool:
    return all(native_core.symbol(name) is not None for name in SYMBOLS)


def _load_key() -> bytes:
    if KEY.exists():
        data = KEY.read_bytes()
        if len(data) != KEY_LEN:
            raise Unavailable("remote.key_corrupted")
        return data
    fresh = bytes(native_core.symbol("remote_random_key")())
    KEY.parent.mkdir(parents=True, exist_ok=True)
    write_private(KEY, fresh)
    os.chmod(KEY, 0o600)
    return fresh


def _read(path: Path) -> bytes | None:
    if not path.exists():
        return None
    if path.stat().st_size > MAX_FILE:
        raise Unavailable("remote.file_too_large")
    return path.read_bytes()


class Keystore:
    def __init__(self) -> None:
        self._lock = threading.RLock()
        self._inner = None

    def _open(self):
        if self._inner is not None:
            return self._inner
        if not available():
            raise Unavailable("remote.native_missing")
        ROOT.mkdir(parents=True, exist_ok=True)
        os.chmod(ROOT, 0o700)
        self._inner = native_core.symbol("RustRemoteVault")(_load_key(), _read(VAULT_FILE), _read(PINS_FILE))
        return self._inner

    def _persist(self) -> None:
        inner = self._inner
        write_private(VAULT_FILE, bytes(inner.snapshot()))
        write_private(PINS_FILE, bytes(inner.pins_snapshot()))
        os.chmod(VAULT_FILE, 0o600)
        os.chmod(PINS_FILE, 0o600)

    def call(self, method: str, *args, persist: bool = False):
        with self._lock:
            inner = self._open()
            result = getattr(inner, method)(*args)
            if persist:
                self._persist()
            return result

    def redact(self, text: str, secrets: list[bytes] | None = None) -> str:
        if not available():
            raise Unavailable("remote.native_missing")
        return native_core.symbol("remote_redact")(text, [bytes(s) for s in (secrets or [])])


keystore = Keystore()
