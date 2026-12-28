from __future__ import annotations

import os
import re
import tempfile
from pathlib import Path

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ed25519

from nxpkg import NxpkgError, key_fingerprint

FINGERPRINT_RE = re.compile(r"^[0-9a-f]{16}$")
MAX_SIGNERS = 64
MAX_PEM_BYTES = 4096


def trusted_signers_dir() -> Path:
    from config import STATE_DIR
    return Path(os.environ.get("NUXIVA_TRUSTED_SIGNERS_DIR", str(STATE_DIR / "trusted_signers")))


def official_signers_dir() -> Path:
    return Path(os.environ.get("NUXIVA_OFFICIAL_SIGNERS_DIR", str(Path(__file__).resolve().parents[2] / "contracts" / "signers")))


def _normalize(pem: bytes) -> tuple[bytes, str]:
    if not pem or len(pem) > MAX_PEM_BYTES:
        raise NxpkgError("invalid_public_key")
    try:
        key = serialization.load_pem_public_key(pem)
    except ValueError as exc:
        raise NxpkgError("invalid_public_key") from exc
    if not isinstance(key, ed25519.Ed25519PublicKey):
        raise NxpkgError("invalid_public_key")
    canonical = key.public_bytes(
        encoding=serialization.Encoding.PEM,
        format=serialization.PublicFormat.SubjectPublicKeyInfo,
    )
    return canonical, key_fingerprint(canonical)


def _read_dir(directory: Path, level: str) -> list[dict]:
    found: list[dict] = []
    if not directory.is_dir():
        return found
    for path in sorted(directory.glob("*.pem")):
        if path.is_symlink() or not path.is_file():
            continue
        try:
            canonical, fingerprint = _normalize(path.read_bytes())
        except (NxpkgError, OSError):
            continue
        found.append({"fingerprint": fingerprint, "level": level, "pem": canonical})
    return found


def list_signers() -> list[dict]:
    official = _read_dir(official_signers_dir(), "official")
    seen = {row["fingerprint"] for row in official}
    user = [row for row in _read_dir(trusted_signers_dir(), "trusted") if row["fingerprint"] not in seen]
    return official + user


def trusted_public_pems() -> list[bytes]:
    return [row["pem"] for row in list_signers()]


def add_signer(pem: bytes) -> dict:
    canonical, fingerprint = _normalize(pem)
    directory = trusted_signers_dir()
    directory.mkdir(parents=True, exist_ok=True)
    if len(list(directory.glob("*.pem"))) >= MAX_SIGNERS:
        raise NxpkgError("too_many_signers")
    target = directory / f"{fingerprint}.pem"
    fd, tmp_name = tempfile.mkstemp(prefix=".signer_", dir=str(directory))
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(canonical)
        os.chmod(tmp_name, 0o600)
        os.replace(tmp_name, target)
    except Exception:
        Path(tmp_name).unlink(missing_ok=True)
        raise
    return {"fingerprint": fingerprint, "level": "trusted"}


def remove_signer(fingerprint: str) -> bool:
    if not FINGERPRINT_RE.match(fingerprint):
        raise NxpkgError("invalid_fingerprint")
    target = trusted_signers_dir() / f"{fingerprint}.pem"
    if not target.is_file() or target.is_symlink():
        return False
    target.unlink()
    return True
