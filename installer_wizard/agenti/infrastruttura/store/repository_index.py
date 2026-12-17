from __future__ import annotations

import base64
import json
from typing import Any

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ed25519

MAX_INDEX_BYTES = 2 * 1024 * 1024
MAX_INDEX_PACKAGES = 200


class IndexInvalid(ValueError):
    pass


def canonical(payload: dict[str, Any]) -> bytes:
    return json.dumps(payload, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def _fingerprint(public_pem: bytes) -> str:
    import hashlib
    return hashlib.sha256(public_pem).hexdigest()[:16]


def sign_index(payload: dict[str, Any], private_key_pem: bytes) -> dict[str, Any]:
    key = serialization.load_pem_private_key(private_key_pem, password=None)
    if not isinstance(key, ed25519.Ed25519PrivateKey):
        raise IndexInvalid("key_must_be_ed25519")
    public_pem = key.public_key().public_bytes(
        encoding=serialization.Encoding.PEM,
        format=serialization.PublicFormat.SubjectPublicKeyInfo,
    )
    return {
        "payload": payload,
        "signature": {
            "algorithm": "Ed25519",
            "public_key_pem": public_pem.decode("utf-8"),
            "signature_b64": base64.b64encode(key.sign(canonical(payload))).decode("ascii"),
        },
    }


def parse_index(raw: bytes) -> dict[str, Any]:
    if len(raw) > MAX_INDEX_BYTES:
        raise IndexInvalid("index_too_large")
    try:
        doc = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, ValueError) as exc:
        raise IndexInvalid("index_not_json") from exc
    if not isinstance(doc, dict) or not isinstance(doc.get("payload"), dict):
        raise IndexInvalid("index_malformed")
    payload = doc["payload"]
    if payload.get("schema") != 1:
        raise IndexInvalid("index_schema_unsupported")
    sequence = payload.get("sequence")
    if isinstance(sequence, bool) or not isinstance(sequence, int) or sequence < 1:
        raise IndexInvalid("index_sequence_invalid")
    packages = payload.get("packages")
    if not isinstance(packages, list) or len(packages) > MAX_INDEX_PACKAGES:
        raise IndexInvalid("index_packages_invalid")
    return doc


def verify_index(doc: dict[str, Any], trusted_public_pems: list[bytes]) -> dict[str, Any]:
    payload = doc["payload"]
    signature = doc.get("signature")
    if not isinstance(signature, dict):
        return {"payload": payload, "trust": "unsigned", "fingerprint": ""}
    try:
        public_pem = str(signature.get("public_key_pem", "")).encode("utf-8")
        key = serialization.load_pem_public_key(public_pem)
        if not isinstance(key, ed25519.Ed25519PublicKey):
            raise IndexInvalid("invalid_public_key")
        key.verify(base64.b64decode(str(signature.get("signature_b64", ""))), canonical(payload))
    except (InvalidSignature, ValueError, TypeError) as exc:
        raise IndexInvalid("invalid_index_signature") from exc
    canonical_pem = key.public_bytes(
        encoding=serialization.Encoding.PEM,
        format=serialization.PublicFormat.SubjectPublicKeyInfo,
    )
    fingerprint = _fingerprint(canonical_pem)
    trusted = {_fingerprint(pem) for pem in trusted_public_pems}
    return {"payload": payload, "trust": "trusted" if fingerprint in trusted else "untrusted", "fingerprint": fingerprint}
