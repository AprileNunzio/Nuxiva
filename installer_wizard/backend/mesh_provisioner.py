from __future__ import annotations

import hashlib
import json
import os
import time
import tomllib
from pathlib import Path
from typing import Any

from config import STATE_DIR

REPO_ROOT = Path(__file__).resolve().parents[2]
EMBODIMENT_DIR = REPO_ROOT / "embodiment"

# Maximum security scopes permitted for each hardware tier (Zero-Trust least privilege).
TIER_ALLOWED_SCOPES: dict[int, set[str]] = {
    0: {"audio.capture", "audio.playback", "gpio.status"},
    1: {
        "audio.capture",
        "audio.playback",
        "display.render",
        "vision.capture",
        "habitat.read",
        "habitat.control",
        "gpio.status",
        "mesh.sync",
    },
    2: {
        "audio.capture",
        "audio.playback",
        "vision.capture",
        "display.render",
        "habitat.read",
        "habitat.control",
        "mesh.sync",
    },
    3: {
        "audio.capture",
        "audio.playback",
        "vision.capture",
        "display.render",
        "actuators.bounded",
        "safety.estop",
        "mesh.sync",
    },
    4: {"*"},
}

GENESIS_HASH = "0" * 64


class ScopeEscalationError(ValueError):
    """Raised when a device tier requests scopes exceeding its Zero-Trust ceiling."""


class LedgerIntegrityError(ValueError):
    """Raised when a hash-chained mesh state block is tampered or invalid."""


def _ledger_file() -> Path:
    return Path(os.environ.get("NUXIVA_MESH_LEDGER_FILE", str(STATE_DIR / "mesh_state_ledger.jsonl")))


def validate_tier_scopes(tier: int, scopes: list[str]) -> list[str]:
    allowed = TIER_ALLOWED_SCOPES.get(tier)
    if allowed is None:
        raise ScopeEscalationError(f"unknown_tier:{tier}")
    if "*" in allowed:
        return list(scopes)
    for scope in scopes:
        if scope not in allowed:
            raise ScopeEscalationError(f"forbidden_scope_for_tier_{tier}:{scope}")
    return list(scopes)


def plan_installation(embodiment_id: str, base_dir: Path | None = None) -> dict[str, Any]:
    """Compute the exact minimal install plan, mesh offload list, and verified scopes for any device."""
    root = base_dir or EMBODIMENT_DIR
    cfg = root / embodiment_id / "embodiment.toml"
    if not cfg.is_file():
        raise KeyError(f"unknown_embodiment:{embodiment_id}")

    parsed = tomllib.loads(cfg.read_text(encoding="utf-8"))
    emb = parsed.get("embodiment") or {}
    mesh = parsed.get("mesh") or {}
    drivers = parsed.get("drivers") or {}
    safety = parsed.get("safety") or {}

    tier = int(mesh.get("tier", 1))
    scopes = validate_tier_scopes(tier, [str(s) for s in (mesh.get("scopes") or [])])

    return {
        "embodiment_id": str(emb.get("id", embodiment_id)),
        "name": str(emb.get("name", embodiment_id)),
        "kind": str(emb.get("kind", "satellite")),
        "tier": tier,
        "role": str(mesh.get("role", "edge")),
        "sync_8080": bool(mesh.get("sync_8080", True)),
        "install_modules": [str(m) for m in (mesh.get("install_modules") or [])],
        "offload_to_mesh": [str(m) for m in (mesh.get("offload") or [])],
        "scopes": scopes,
        "transports": [str(t) for t in (drivers.get("transports") or [])],
        "estop_required": bool(safety.get("estop_required", False)),
        "urdf": str(emb.get("urdf", "")),
    }


def list_device_plans(base_dir: Path | None = None) -> list[dict[str, Any]]:
    root = base_dir or EMBODIMENT_DIR
    if not root.exists():
        return []
    plans: list[dict[str, Any]] = []
    for cfg in sorted(root.glob("*/embodiment.toml")):
        plans.append(plan_installation(cfg.parent.name, base_dir=root))
    return sorted(plans, key=lambda p: (p["tier"], p["embodiment_id"]))


def _compute_block_hash(block: dict[str, Any]) -> str:
    canonical = {
        "index": block["index"],
        "timestamp": block["timestamp"],
        "node_id": block["node_id"],
        "section": block["section"],
        "action": block["action"],
        "payload": block["payload"],
        "prev_hash": block["prev_hash"],
    }
    raw = json.dumps(canonical, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return hashlib.sha256(raw).hexdigest()


class MeshStateLedger:
    """Append-only SHA-256 hash-chained ledger synchronizing all port 8080 sections across the mesh."""

    def __init__(self, ledger_path: Path | None = None):
        self._path_override = ledger_path

    @property
    def path(self) -> Path:
        return self._path_override if self._path_override is not None else _ledger_file()

    def read_blocks(self) -> list[dict[str, Any]]:
        p = self.path
        if not p.is_file():
            return []
        blocks: list[dict[str, Any]] = []
        for line in p.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if line:
                blocks.append(json.loads(line))
        return blocks

    def verify_chain(self) -> dict[str, Any]:
        blocks = self.read_blocks()
        prev = GENESIS_HASH
        for idx, blk in enumerate(blocks):
            if blk.get("index") != idx:
                raise LedgerIntegrityError(f"index_mismatch_at_{idx}")
            if blk.get("prev_hash") != prev:
                raise LedgerIntegrityError(f"broken_prev_hash_at_{idx}")
            expected = _compute_block_hash(blk)
            if blk.get("block_hash") != expected:
                raise LedgerIntegrityError(f"tampered_block_at_{idx}")
            prev = expected
        return {"valid": True, "length": len(blocks), "head_hash": prev}

    def append_state_change(
        self,
        section: str,
        action: str,
        payload: dict[str, Any],
        *,
        node_id: str = "brain-local",
    ) -> dict[str, Any]:
        blocks = self.read_blocks()
        if blocks:
            last = blocks[-1]
            prev_hash = str(last["block_hash"])
            index = int(last["index"]) + 1
        else:
            prev_hash = GENESIS_HASH
            index = 0

        block: dict[str, Any] = {
            "index": index,
            "timestamp": round(time.time(), 3),
            "node_id": node_id,
            "section": section,
            "action": action,
            "payload": payload,
            "prev_hash": prev_hash,
        }
        block["block_hash"] = _compute_block_hash(block)

        p = self.path
        p.parent.mkdir(parents=True, exist_ok=True)
        with p.open("a", encoding="utf-8") as fh:
            fh.write(json.dumps(block, sort_keys=True, ensure_ascii=False) + "\n")
        return block

    def enroll_node(
        self,
        node_id: str,
        embodiment_id: str,
        public_key_fp: str = "",
        *,
        display_name: str = "",
        aliases: list[str] | None = None,
        room: str = "",
        nearby_objects: list[str] | None = None,
    ) -> dict[str, Any]:
        plan = plan_installation(embodiment_id)
        clean_aliases = [str(a).strip() for a in (aliases or []) if str(a).strip()]
        return self.append_state_change(
            "mesh.nodes",
            "ENROLL_NODE",
            {
                "node_id": node_id,
                "display_name": display_name.strip() or node_id,
                "aliases": clean_aliases,
                "room": room.strip(),
                "nearby_objects": [str(o).strip() for o in (nearby_objects or []) if str(o).strip()],
                "embodiment_id": embodiment_id,
                "tier": plan["tier"],
                "scopes": plan["scopes"],
                "public_key_fp": public_key_fp,
            },
        )

    def revoke_node(self, node_id: str, reason: str = "manual_revoke") -> dict[str, Any]:
        return self.append_state_change(
            "mesh.nodes",
            "REVOKE_NODE",
            {"node_id": node_id, "reason": reason},
        )

    def node_registry_state(self) -> dict[str, dict[str, Any]]:
        nodes: dict[str, dict[str, Any]] = {}
        for blk in self.read_blocks():
            if blk.get("section") != "mesh.nodes":
                continue
            payload = blk.get("payload") or {}
            nid = str(payload.get("node_id", ""))
            if not nid:
                continue
            if blk.get("action") == "ENROLL_NODE":
                nodes[nid] = {**payload, "revoked": False}
            elif blk.get("action") == "REVOKE_NODE":
                entry = nodes.setdefault(nid, {"node_id": nid})
                entry["revoked"] = True
                entry["revoke_reason"] = str(payload.get("reason", ""))
        return nodes

    def resolve_node(self, query: str, *, required_scope: str | None = None) -> dict[str, Any] | None:
        """Resolve a human/voice name (e.g. 'Ferro Vecchio'), alias, or node_id to an active mesh node."""
        needle = " ".join(str(query or "").strip().lower().split())
        if not needle:
            return None
        for node in self.node_registry_state().values():
            if node.get("revoked"):
                continue
            names = {
                str(node.get("node_id", "")).strip().lower(),
                str(node.get("display_name", "")).strip().lower(),
                *(str(a).strip().lower() for a in (node.get("aliases") or [])),
            }
            if needle not in names:
                continue
            if required_scope:
                scopes = set(node.get("scopes") or [])
                if "*" not in scopes and required_scope not in scopes:
                    raise ScopeEscalationError(f"node_missing_scope:{node['node_id']}:{required_scope}")
            return node
        return None

    def status(self, tail: int = 20) -> dict[str, Any]:
        check = self.verify_chain()
        blocks = self.read_blocks()
        return {
            **check,
            "nodes": list(self.node_registry_state().values()),
            "recent_blocks": blocks[-tail:],
        }


mesh_ledger = MeshStateLedger()
