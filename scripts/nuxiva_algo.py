#!/usr/bin/env python3
"""Nuxiva Algorithm Developer SDK CLI.

Usage:
  python3 scripts/nuxiva_algo.py init <slot> <algo_id> [--author NAME] [--out DIR]
  python3 scripts/nuxiva_algo.py keygen [--out DIR]
  python3 scripts/nuxiva_algo.py test <algo_dir>
  python3 scripts/nuxiva_algo.py pack <algo_dir> [--key PRIV.PEM] [--out FILE.nxpkg]
  python3 scripts/nuxiva_algo.py verify <file.nxpkg> [--require-signature]
  python3 scripts/nuxiva_algo.py install <file.nxpkg> [--require-signature]
  python3 scripts/nuxiva_algo.py index-sign <index.json> --key PRIV.PEM [--out FILE]
  python3 scripts/nuxiva_algo.py index-hash <file.nxpkg>
"""
from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import sys
import tomllib
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
BACKEND_DIR = REPO_ROOT / "installer_wizard" / "backend"
for p in (str(REPO_ROOT), str(BACKEND_DIR)):
    if p not in sys.path:
        sys.path.insert(0, p)

from anatomy_dispatcher import CONFORMANCE_VECTORS, _run_python_entrypoint  # noqa: E402
from anatomy_scanner import ID_RE, SLOT_RE  # noqa: E402
from nxpkg import generate_keypair, install_nxpkg, key_fingerprint, pack_nxpkg, validate_permissions, verify_nxpkg  # noqa: E402


TEMPLATE_PY_BY_SLOT = {
    "senses.vision.gesture": '''"""Custom hand gesture recognition algorithm for Nuxiva."""


def run(payload: dict) -> dict:
    landmarks = payload.get("landmarks") or []
    gesture = "peace" if len(landmarks) >= 5 else "none"
    return {"gesture": gesture, "confidence": 0.95 if landmarks else 0.0}
''',
    "senses.hearing.denoise": '''"""Custom audio denoise algorithm for Nuxiva."""


def run(payload: dict) -> dict:
    samples = payload.get("samples") or []
    return {"samples": [round(float(s) * 0.9, 6) for s in samples], "sample_rate": int(payload.get("sample_rate", 16000))}
''',
}

DEFAULT_TEMPLATE_PY = '''"""Custom Nuxiva algorithm."""


def run(payload: dict) -> dict:
    return {"ok": True, "input_keys": sorted(payload.keys())}
'''


def cmd_init(args: argparse.Namespace) -> int:
    if not SLOT_RE.match(args.slot):
        print(f"Invalid slot: {args.slot}", file=sys.stderr)
        return 2
    if not ID_RE.match(args.algo_id):
        print(f"Invalid algorithm id: {args.algo_id}", file=sys.stderr)
        return 2

    target = Path(args.out) / args.algo_id
    (target / "payload").mkdir(parents=True, exist_ok=True)

    manifest = f"""[algorithm]
id = "{args.algo_id}"
name = "{args.name or args.algo_id.replace('_', ' ').title()}"
description = "{args.description or f'Custom algorithm for {args.slot}'}"
version = "1.0.0"
slot = "{args.slot}"
contract = "{args.slot}@1"
author = "{args.author}"
license = "MIT"
language = "python"
default = false
source = "store"
entrypoint = "payload/algo.py:run"

[permissions]
reads = ["{args.slot}.input"]
writes = ["{args.slot}.output"]
network = false
filesystem = "none"
actuators = false

[requirements]
ram_mb = 64
gpu = "none"
platforms = ["linux-x86_64", "linux-arm64"]
"""
    (target / "manifest.toml").write_text(manifest, encoding="utf-8")
    (target / "payload" / "algo.py").write_text(
        TEMPLATE_PY_BY_SLOT.get(args.slot, DEFAULT_TEMPLATE_PY),
        encoding="utf-8",
    )
    (target / "README.md").write_text(f"# {args.algo_id}\n\nSlot: `{args.slot}`\n", encoding="utf-8")
    print(json.dumps({"ok": True, "created": str(target)}, indent=2))
    return 0


def cmd_keygen(args: argparse.Namespace) -> int:
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    priv, pub = generate_keypair()
    priv_path = out_dir / "author_private.pem"
    pub_path = out_dir / "author_public.pem"
    priv_path.write_bytes(priv)
    pub_path.write_bytes(pub)
    print(json.dumps({"ok": True, "private_key": str(priv_path), "public_key": str(pub_path), "fingerprint": key_fingerprint(pub)}, indent=2))
    return 0


def cmd_test(args: argparse.Namespace) -> int:
    algo_dir = Path(args.algo_dir).resolve()
    manifest_file = algo_dir / "manifest.toml"
    if not manifest_file.is_file():
        print("Missing manifest.toml", file=sys.stderr)
        return 1
    parsed = tomllib.loads(manifest_file.read_text(encoding="utf-8"))
    algo = parsed.get("algorithm") or {}
    slot = str(algo.get("slot", ""))
    perms = validate_permissions(slot, parsed.get("permissions"))

    ep = str(algo.get("entrypoint", "payload/algo.py:run"))
    rel_file, _, func_name = ep.partition(":")
    entry_file = (algo_dir / rel_file).resolve()
    vectors = CONFORMANCE_VECTORS.get(slot, [{"name": "generic_probe", "input": {"probe": True}, "required_keys": ()}])

    results = []
    passed = True
    for vec in vectors:
        out = _run_python_entrypoint(entry_file, func_name or "run", vec["input"], allow_network=perms["network"], timeout_ms=500)
        missing = [k for k in vec["required_keys"] if k not in out]
        ok = not missing
        if not ok:
            passed = False
        results.append({"name": vec["name"], "passed": ok, "missing_keys": missing, "output": out})

    print(json.dumps({"passed": passed, "slot": slot, "id": algo.get("id"), "checks": results}, indent=2))
    return 0 if passed else 1


def cmd_pack(args: argparse.Namespace) -> int:
    algo_dir = Path(args.algo_dir).resolve()
    out = Path(args.out) if args.out else algo_dir.with_suffix(".nxpkg")
    priv = Path(args.key).read_bytes() if args.key else None
    res = pack_nxpkg(algo_dir, out, private_key_pem=priv)
    print(json.dumps(res, indent=2))
    return 0


def cmd_verify(args: argparse.Namespace) -> int:
    res = verify_nxpkg(Path(args.package), require_signature=args.require_signature)
    res.pop("manifest", None)
    print(json.dumps(res, indent=2))
    return 0


def cmd_install(args: argparse.Namespace) -> int:
    res = install_nxpkg(Path(args.package), require_signature=args.require_signature)
    res.pop("manifest", None)
    print(json.dumps(res, indent=2))
    return 0


def _repository_index_module():
    path = REPO_ROOT / "installer_wizard" / "agenti" / "infrastruttura" / "store" / "repository_index.py"
    spec = importlib.util.spec_from_file_location("nuxiva_repository_index", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def cmd_index_sign(args: argparse.Namespace) -> int:
    module = _repository_index_module()
    payload = json.loads(Path(args.index).read_text(encoding="utf-8"))
    document = module.sign_index(payload, Path(args.key).read_bytes())
    module.parse_index(json.dumps(document).encode("utf-8"))
    out = Path(args.out) if args.out else Path(args.index).with_suffix(".signed.json")
    out.write_text(json.dumps(document, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps({"signed_index": str(out), "packages": len(payload.get("packages", []))}, indent=2))
    return 0


def cmd_index_hash(args: argparse.Namespace) -> int:
    print(hashlib.sha256(Path(args.package).read_bytes()).hexdigest())
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="nuxiva_algo", description="Nuxiva Algorithm Developer SDK")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_init = sub.add_parser("init", help="Scaffold a new pluggable algorithm")
    p_init.add_argument("slot")
    p_init.add_argument("algo_id")
    p_init.add_argument("--name", default="")
    p_init.add_argument("--description", default="")
    p_init.add_argument("--author", default="Community")
    p_init.add_argument("--out", default=".")
    p_init.set_defaults(func=cmd_init)

    p_key = sub.add_parser("keygen", help="Generate Ed25519 author signing keypair")
    p_key.add_argument("--out", default=".")
    p_key.set_defaults(func=cmd_keygen)

    p_test = sub.add_parser("test", help="Run conformance and sandbox checks on a local algorithm folder")
    p_test.add_argument("algo_dir")
    p_test.set_defaults(func=cmd_test)

    p_pack = sub.add_parser("pack", help="Package and optionally sign an algorithm into .nxpkg")
    p_pack.add_argument("algo_dir")
    p_pack.add_argument("--key", default="")
    p_pack.add_argument("--out", default="")
    p_pack.set_defaults(func=cmd_pack)

    p_ver = sub.add_parser("verify", help="Verify checksums, permissions, and Ed25519 signature of a .nxpkg")
    p_ver.add_argument("package")
    p_ver.add_argument("--require-signature", action="store_true")
    p_ver.set_defaults(func=cmd_verify)

    p_inst = sub.add_parser("install", help="Atomically install a .nxpkg into Nuxiva")
    p_inst.add_argument("package")
    p_inst.add_argument("--require-signature", action="store_true")
    p_inst.set_defaults(func=cmd_install)

    p_sign = sub.add_parser("index-sign", help="Sign a repository index with an Ed25519 key")
    p_sign.add_argument("index")
    p_sign.add_argument("--key", required=True)
    p_sign.add_argument("--out", default="")
    p_sign.set_defaults(func=cmd_index_sign)

    p_hash = sub.add_parser("index-hash", help="Print the SHA-256 to pin a .nxpkg in a repository index")
    p_hash.add_argument("package")
    p_hash.set_defaults(func=cmd_index_hash)

    args = parser.parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    sys.exit(main())
