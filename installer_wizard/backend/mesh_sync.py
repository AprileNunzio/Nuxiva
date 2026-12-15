from __future__ import annotations

import base64
import hashlib
import hmac
import json
import time
from pathlib import Path
from typing import Any, Dict, List, Optional

from mesh_provisioner import MeshStateLedger

MAX_SKEW_SECONDS = 120


class MeshSyncError(ValueError):
    """Raised when a signed P2P mesh heartbeat or ledger envelope fails verification."""


def _canonical(payload: Dict[str, Any]) -> bytes:
    return json.dumps(payload, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def sign_envelope(payload: Dict[str, Any], secret_or_key: bytes) -> Dict[str, Any]:
    """Sign a mesh payload using Ed25519 (32-byte seed) or HMAC-SHA256 fallback."""
    body = {**payload, "ts": int(payload.get("ts") or time.time())}
    raw = _canonical(body)
    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        if len(secret_or_key) == 32:
            priv = Ed25519PrivateKey.from_private_bytes(secret_or_key)
            sig = priv.sign(raw)
            return {"payload": body, "alg": "ed25519", "sig": base64.b64encode(sig).decode("ascii")}
    except Exception:
        pass
    mac = hmac.new(secret_or_key, raw, hashlib.sha256).digest()
    return {"payload": body, "alg": "hmac-sha256", "sig": base64.b64encode(mac).decode("ascii")}


def verify_envelope(envelope: Dict[str, Any], verify_key: bytes, *, now: Optional[float] = None) -> Dict[str, Any]:
    """Verify envelope signature and anti-replay timestamp window."""
    if not isinstance(envelope, dict) or not isinstance(envelope.get("payload"), dict):
        raise MeshSyncError("invalid_envelope")
    payload = envelope["payload"]
    alg = str(envelope.get("alg", ""))
    sig_b64 = str(envelope.get("sig", ""))
    ts = int(payload.get("ts") or 0)
    current = int(now if now is not None else time.time())
    if abs(current - ts) > MAX_SKEW_SECONDS:
        raise MeshSyncError("envelope_timestamp_out_of_window")
    try:
        sig = base64.b64decode(sig_b64.encode("ascii"), validate=True)
    except Exception as exc:
        raise MeshSyncError("invalid_signature_encoding") from exc
    raw = _canonical(payload)
    if alg == "ed25519":
        try:
            from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
            pub = Ed25519PublicKey.from_public_bytes(verify_key)
            pub.verify(sig, raw)
            return payload
        except Exception as exc:
            raise MeshSyncError("ed25519_verification_failed") from exc
    if alg == "hmac-sha256":
        expected = hmac.new(verify_key, raw, hashlib.sha256).digest()
        if not hmac.compare_digest(expected, sig):
            raise MeshSyncError("hmac_verification_failed")
        return payload
    raise MeshSyncError(f"unsupported_algorithm:{alg}")


class MeshSyncStore:
    """Stores verified remote node peripheral snapshots and pending remote config actions."""

    def __init__(self, state_dir: Optional[Path] = None, ledger: Optional[MeshStateLedger] = None) -> None:
        base = state_dir or (Path.home() / ".nuxiva" / "mesh_sync")
        self._dir = Path(base)
        self._dir.mkdir(parents=True, exist_ok=True)
        self._snapshots_path = self._dir / "remote_peripherals.json"
        self._queue_path = self._dir / "pending_configs.json"
        self._ledger = ledger or MeshStateLedger()

    def _read_json(self, path: Path) -> Dict[str, Any]:
        if not path.exists():
            return {}
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
            return data if isinstance(data, dict) else {}
        except Exception:
            return {}

    def _write_json(self, path: Path, data: Dict[str, Any]) -> None:
        tmp = path.with_suffix(".tmp")
        tmp.write_text(json.dumps(data, indent=2, ensure_ascii=False), encoding="utf-8")
        tmp.replace(path)

    def ingest_heartbeat(
        self,
        envelope: Dict[str, Any],
        verify_key: bytes,
        *,
        now: Optional[float] = None,
    ) -> Dict[str, Any]:
        payload = verify_envelope(envelope, verify_key, now=now)
        node_id = str(payload.get("node_id") or "").strip()
        if not node_id:
            raise MeshSyncError("missing_node_id")

        peripherals_scan = payload.get("peripherals_scan")
        if isinstance(peripherals_scan, dict):
            snaps = self._read_json(self._snapshots_path)
            snaps[node_id] = {
                **peripherals_scan,
                "node_id": node_id,
                "remote": True,
                "synced_at": int(now if now is not None else time.time()),
            }
            self._write_json(self._snapshots_path, snaps)

        vitals = payload.get("vitals")
        if isinstance(vitals, dict):
            vpath = self._dir / "remote_vitals.json"
            allv = self._read_json(vpath)
            allv[node_id] = {**vitals, "synced_at": int(now if now is not None else time.time())}
            self._write_json(vpath, allv)

        merged_blocks = 0
        incoming = payload.get("ledger_entries")
        if isinstance(incoming, list):
            merged_blocks = self._merge_entries(incoming, node_id)

        pending = self.drain_pending_configs(node_id)
        return {
            "ok": True,
            "node_id": node_id,
            "merged_ledger_blocks": merged_blocks,
            "pending_configs": pending,
            "ledger_head": self._ledger.status().get("head_hash", ""),
        }

    def _merge_entries(self, entries: List[Dict[str, Any]], source_node: str) -> int:
        existing_hashes = {e.get("hash") for e in self._ledger.read_blocks()}
        merged = 0
        for item in entries:
            if not isinstance(item, dict):
                continue
            h = item.get("hash")
            if h and h in existing_hashes:
                continue
            section = str(item.get("section") or "mesh.sync")
            action = str(item.get("action") or "REMOTE_SYNC")
            data = item.get("payload") if isinstance(item.get("payload"), dict) else {}
            self._ledger.append_state_change(section, action, {**data, "synced_from": source_node})
            merged += 1
        return merged

    def get_remote_vitals(self, node_id: str) -> Optional[Dict[str, Any]]:
        v = self._read_json(self._dir / "remote_vitals.json").get(node_id)
        return v if isinstance(v, dict) else None

    def get_remote_peripherals(self, node_id: str) -> Optional[Dict[str, Any]]:
        snaps = self._read_json(self._snapshots_path)
        snap = snaps.get(node_id)
        return snap if isinstance(snap, dict) else None

    def enqueue_remote_config(
        self,
        node_id: str,
        peripheral_id: str,
        kind: str,
        values: Dict[str, Any],
        operator: str = "admin",
    ) -> Dict[str, Any]:
        queue = self._read_json(self._queue_path)
        items = list(queue.get(node_id) or [])
        entry = {
            "peripheral_id": peripheral_id,
            "kind": kind,
            "values": dict(values),
            "operator": operator,
            "queued_at": int(time.time()),
        }
        items.append(entry)
        queue[node_id] = items
        self._write_json(self._queue_path, queue)
        return entry

    def drain_pending_configs(self, node_id: str) -> List[Dict[str, Any]]:
        queue = self._read_json(self._queue_path)
        items = list(queue.pop(node_id, []) or [])
        if items:
            self._write_json(self._queue_path, queue)
        return items
