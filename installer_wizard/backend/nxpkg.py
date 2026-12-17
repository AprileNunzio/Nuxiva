from __future__ import annotations

import base64
import hashlib
import json
import re
import shutil
import tempfile
import tomllib
import zipfile
from pathlib import Path
from typing import Any

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ed25519

from anatomy_scanner import ID_RE, SLOT_RE, user_algorithms_dir

ALLOWED_FS_MODES = ("none", "sandbox_tmp")
MAX_PACKAGE_BYTES = 128 * 1024 * 1024
MAX_PACKAGE_FILES = 512
MAX_MEMBER_BYTES = 64 * 1024 * 1024
MAX_UNCOMPRESSED_BYTES = 256 * 1024 * 1024
MAX_COMPRESSION_RATIO = 200
VERSION_RE = re.compile(r"\d+")


class NxpkgError(ValueError):
    """Raised when a .nxpkg archive is malformed, unsigned, or unsafe."""


def generate_keypair() -> tuple[bytes, bytes]:
    """Generate an Ed25519 (private_pem, public_pem) keypair for algorithm authors."""
    priv = ed25519.Ed25519PrivateKey.generate()
    priv_pem = priv.private_bytes(
        encoding=serialization.Encoding.PEM,
        format=serialization.PrivateFormat.PKCS8,
        encryption_algorithm=serialization.NoEncryption(),
    )
    pub_pem = priv.public_key().public_bytes(
        encoding=serialization.Encoding.PEM,
        format=serialization.PublicFormat.SubjectPublicKeyInfo,
    )
    return priv_pem, pub_pem


def key_fingerprint(public_pem: bytes) -> str:
    return hashlib.sha256(public_pem).hexdigest()[:16]


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _parse_manifest_bytes(name: str, raw: bytes) -> dict[str, Any]:
    text = raw.decode("utf-8")
    return tomllib.loads(text) if name.endswith(".toml") else json.loads(text)


HOST_RE = re.compile(r"^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+$")


def _clean_hosts(values: Any) -> list[str]:
    hosts: list[str] = []
    for value in list(values or [])[:16]:
        host = str(value).strip().lower().rstrip(".")
        if re.fullmatch(r"[0-9.]+", host) or ":" in host or not HOST_RE.match(host):
            raise NxpkgError(f"invalid_host:{value}")
        if host not in hosts:
            hosts.append(host)
    return hosts


def validate_permissions(slot: str, perms: dict[str, Any] | None) -> dict[str, Any]:
    """Validate and normalize declared sandbox permissions for an algorithm slot."""
    raw = perms if isinstance(perms, dict) else {}
    domain = slot.split(".", 1)[0]
    network = bool(raw.get("network", False))
    actuators = bool(raw.get("actuators", False))
    fs_mode = str(raw.get("filesystem", "none")).strip()
    hosts = _clean_hosts(raw.get("hosts"))
    reads = [str(x) for x in (raw.get("reads") or [])]
    writes = [str(x) for x in (raw.get("writes") or [])]

    if fs_mode not in ALLOWED_FS_MODES:
        raise NxpkgError(f"forbidden_filesystem_mode:{fs_mode}")
    if actuators and domain in ("senses", "mind", "immune"):
        raise NxpkgError(f"forbidden_actuators_for_domain:{domain}")

    return {
        "reads": reads,
        "writes": writes,
        "network": network,
        "hosts": hosts,
        "filesystem": fs_mode,
        "actuators": actuators,
    }


def _validate_manifest_dict(data: dict[str, Any]) -> tuple[dict[str, Any], dict[str, Any]]:
    algo = data.get("algorithm") if isinstance(data.get("algorithm"), dict) else None
    if not isinstance(algo, dict):
        raise NxpkgError("missing_algorithm_section")
    algo_id = str(algo.get("id", "")).strip()
    slot = str(algo.get("slot", "")).strip()
    if not ID_RE.match(algo_id):
        raise NxpkgError(f"invalid_algorithm_id:{algo_id}")
    if not SLOT_RE.match(slot):
        raise NxpkgError(f"invalid_slot:{slot}")
    perms = validate_permissions(slot, data.get("permissions"))
    if perms["network"] and not perms["hosts"]:
        raise NxpkgError("network_requires_hosts")
    return algo, perms


def pack_nxpkg(source_dir: Path, output_path: Path, private_key_pem: bytes | None = None) -> dict[str, Any]:
    """Package an algorithm directory into a verifiable (and optionally Ed25519-signed) .nxpkg archive."""
    src = Path(source_dir).resolve()
    if not src.is_dir():
        raise NxpkgError(f"source_not_directory:{src}")

    manifest_file = src / "manifest.toml"
    if not manifest_file.is_file():
        manifest_file = src / "manifest.json"
    if not manifest_file.is_file():
        raise NxpkgError("missing_manifest")

    manifest_bytes = manifest_file.read_bytes()
    parsed = _parse_manifest_bytes(manifest_file.name, manifest_bytes)
    algo, perms = _validate_manifest_dict(parsed)

    files: dict[str, bytes] = {manifest_file.name: manifest_bytes}
    for path in sorted(src.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(src).as_posix()
        if rel in ("checksums.json", "signature.json", manifest_file.name):
            continue
        if "__pycache__" in path.parts or path.suffix == ".pyc":
            continue
        files[rel] = path.read_bytes()

    checksums = {name: _sha256_bytes(blob) for name, blob in sorted(files.items())}
    checksums_bytes = json.dumps(checksums, sort_keys=True, indent=2).encode("utf-8")

    signature_blob: bytes | None = None
    fingerprint = ""
    if private_key_pem is not None:
        priv = serialization.load_pem_private_key(private_key_pem, password=None)
        if not isinstance(priv, ed25519.Ed25519PrivateKey):
            raise NxpkgError("key_must_be_ed25519")
        pub_pem = priv.public_key().public_bytes(
            encoding=serialization.Encoding.PEM,
            format=serialization.PublicFormat.SubjectPublicKeyInfo,
        )
        sig = priv.sign(checksums_bytes)
        fingerprint = key_fingerprint(pub_pem)
        sig_doc = {
            "algorithm": "Ed25519",
            "fingerprint": fingerprint,
            "public_key_pem": pub_pem.decode("utf-8"),
            "signature_b64": base64.b64encode(sig).decode("ascii"),
        }
        signature_blob = json.dumps(sig_doc, sort_keys=True, indent=2).encode("utf-8")

    out = Path(output_path)
    out.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for name, blob in sorted(files.items()):
            zf.writestr(name, blob)
        zf.writestr("checksums.json", checksums_bytes)
        if signature_blob is not None:
            zf.writestr("signature.json", signature_blob)

    return {
        "package": str(out),
        "id": algo["id"],
        "slot": algo["slot"],
        "version": str(algo.get("version", "1.0.0")),
        "signed": signature_blob is not None,
        "fingerprint": fingerprint,
        "files": len(files),
        "permissions": perms,
    }


def _safe_member_name(name: str) -> str:
    if name.startswith("/") or name.startswith("\\") or ".." in Path(name).parts:
        raise NxpkgError(f"unsafe_archive_path:{name}")
    return name


def _check_archive_limits(zf: zipfile.ZipFile) -> None:
    infos = zf.infolist()
    if len(infos) > MAX_PACKAGE_FILES:
        raise NxpkgError("too_many_files")
    names = [i.filename for i in infos]
    if len(names) != len(set(names)):
        raise NxpkgError("duplicate_archive_entries")
    total = 0
    for info in infos:
        if info.is_dir():
            continue
        mode = (info.external_attr >> 16) & 0o170000
        if mode and mode != 0o100000:
            raise NxpkgError(f"unsupported_entry_type:{info.filename}")
        if info.file_size > MAX_MEMBER_BYTES:
            raise NxpkgError(f"member_too_large:{info.filename}")
        if info.compress_size and info.file_size / info.compress_size > MAX_COMPRESSION_RATIO:
            raise NxpkgError(f"suspicious_compression_ratio:{info.filename}")
        total += info.file_size
        if total > MAX_UNCOMPRESSED_BYTES:
            raise NxpkgError("uncompressed_size_exceeded")


def _read_member(zf: zipfile.ZipFile, name: str) -> bytes:
    info = zf.getinfo(name)
    with zf.open(info) as handle:
        data = handle.read(info.file_size + 1)
    if len(data) != info.file_size:
        raise NxpkgError(f"size_mismatch:{name}")
    return data


def verify_nxpkg(
    pkg_path: Path,
    *,
    trusted_public_pems: list[bytes] | None = None,
    require_signature: bool = False,
) -> dict[str, Any]:
    """Verify archive safety, manifest schema, permissions, SHA-256 checksums, and Ed25519 signature."""
    path = Path(pkg_path)
    if not path.is_file():
        raise NxpkgError("package_not_found")
    if path.stat().st_size > MAX_PACKAGE_BYTES:
        raise NxpkgError("package_too_large")

    with zipfile.ZipFile(path, "r") as zf:
        _check_archive_limits(zf)
        names = [_safe_member_name(n) for n in zf.namelist()]
        if "checksums.json" not in names:
            raise NxpkgError("missing_checksums")
        manifest_name = "manifest.toml" if "manifest.toml" in names else ("manifest.json" if "manifest.json" in names else "")
        if not manifest_name:
            raise NxpkgError("missing_manifest")

        checksums_bytes = _read_member(zf, "checksums.json")
        checksums = json.loads(checksums_bytes.decode("utf-8"))
        if not isinstance(checksums, dict) or manifest_name not in checksums:
            raise NxpkgError("invalid_checksums")

        payload_names = {n for n in names if not n.endswith("/") and n not in ("checksums.json", "signature.json")}
        if set(checksums.keys()) != payload_names:
            raise NxpkgError("checksum_file_list_mismatch")

        for name, expected_hash in checksums.items():
            actual = _sha256_bytes(_read_member(zf, name))
            if actual != expected_hash:
                raise NxpkgError(f"checksum_mismatch:{name}")

        parsed = _parse_manifest_bytes(manifest_name, _read_member(zf, manifest_name))
        algo, perms = _validate_manifest_dict(parsed)

        signed = False
        trusted = False
        fingerprint = ""
        if "signature.json" in names:
            sig_doc = json.loads(_read_member(zf, "signature.json").decode("utf-8"))
            pub_pem = str(sig_doc.get("public_key_pem", "")).encode("utf-8")
            sig_raw = base64.b64decode(str(sig_doc.get("signature_b64", "")))
            pub = serialization.load_pem_public_key(pub_pem)
            if not isinstance(pub, ed25519.Ed25519PublicKey):
                raise NxpkgError("invalid_public_key")
            try:
                pub.verify(sig_raw, checksums_bytes)
            except InvalidSignature as exc:
                raise NxpkgError("invalid_signature") from exc
            signed = True
            fingerprint = key_fingerprint(pub_pem)
            if trusted_public_pems is not None:
                trusted_fps = {key_fingerprint(k) for k in trusted_public_pems}
                trusted = fingerprint in trusted_fps
                if not trusted:
                    raise NxpkgError(f"untrusted_signer:{fingerprint}")
        elif require_signature:
            raise NxpkgError("signature_required")

    return {
        "ok": True,
        "id": str(algo["id"]),
        "name": str(algo.get("name", algo["id"])),
        "slot": str(algo["slot"]),
        "version": str(algo.get("version", "1.0.0")),
        "signed": signed,
        "trusted": trusted,
        "fingerprint": fingerprint,
        "permissions": perms,
        "manifest": parsed,
    }


def _version_tuple(value: str) -> tuple[int, ...]:
    parts = tuple(int(x) for x in VERSION_RE.findall(str(value)))
    if not parts:
        raise NxpkgError(f"invalid_version:{value}")
    return parts


def _installed_version(target_dir: Path) -> str | None:
    for name in ("manifest.toml", "manifest.json"):
        candidate = target_dir / name
        if candidate.is_file():
            try:
                parsed = _parse_manifest_bytes(name, candidate.read_bytes())
            except (ValueError, UnicodeDecodeError):
                return None
            algo = parsed.get("algorithm")
            if isinstance(algo, dict):
                return str(algo.get("version", "1.0.0"))
    return None


def _rollback_dir(base: Path, slot: str, algo_id: str) -> Path:
    return base.parent / f"{base.name}_rollback" / Path(*slot.split(".")) / algo_id


def install_nxpkg(
    pkg_path: Path,
    *,
    user_dir: Path | None = None,
    trusted_public_pems: list[bytes] | None = None,
    require_signature: bool = False,
    allow_downgrade: bool = False,
) -> dict[str, Any]:
    """Verify and atomically install a .nxpkg archive, keeping the previous version for rollback."""
    info = verify_nxpkg(pkg_path, trusted_public_pems=trusted_public_pems, require_signature=require_signature)
    base = user_dir if user_dir is not None else user_algorithms_dir()
    target_dir = base / Path(*info["slot"].split(".")) / info["id"]
    target_dir.parent.mkdir(parents=True, exist_ok=True)

    previous = _installed_version(target_dir) if target_dir.exists() else None
    if previous is not None and not allow_downgrade:
        if _version_tuple(info["version"]) <= _version_tuple(previous):
            raise NxpkgError(f"version_not_newer:{info['version']}<={previous}")

    staging = Path(tempfile.mkdtemp(prefix=f".stage_{info['id']}_", dir=str(target_dir.parent)))
    keep = _rollback_dir(base, info["slot"], info["id"])
    moved = False
    try:
        with zipfile.ZipFile(pkg_path, "r") as zf:
            for member in zf.namelist():
                safe = _safe_member_name(member)
                if safe.endswith("/"):
                    continue
                dest = (staging / safe).resolve()
                if not dest.is_relative_to(staging.resolve()):
                    raise NxpkgError(f"unsafe_archive_path:{member}")
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(_read_member(zf, member))

        if target_dir.exists():
            keep.parent.mkdir(parents=True, exist_ok=True)
            if keep.exists():
                shutil.rmtree(keep, ignore_errors=True)
            target_dir.replace(keep)
            moved = True

        staging.replace(target_dir)
    except Exception:
        if staging.exists():
            shutil.rmtree(staging, ignore_errors=True)
        if moved and keep.exists() and not target_dir.exists():
            keep.replace(target_dir)
        raise

    return {**info, "installed_path": str(target_dir), "previous_version": previous}


def rollback_nxpkg(slot: str, algo_id: str, *, user_dir: Path | None = None) -> dict[str, Any]:
    """Restore the version that was active before the last install of an algorithm."""
    if not SLOT_RE.match(slot) or not ID_RE.match(algo_id):
        raise NxpkgError("invalid_target")
    base = user_dir if user_dir is not None else user_algorithms_dir()
    target_dir = base / Path(*slot.split(".")) / algo_id
    keep = _rollback_dir(base, slot, algo_id)
    if not keep.is_dir():
        raise NxpkgError("no_rollback_available")
    discard = target_dir.parent / f".discard_{algo_id}"
    if discard.exists():
        shutil.rmtree(discard, ignore_errors=True)
    if target_dir.exists():
        target_dir.replace(discard)
    keep.replace(target_dir)
    shutil.rmtree(discard, ignore_errors=True)
    return {"id": algo_id, "slot": slot, "version": _installed_version(target_dir), "installed_path": str(target_dir)}
