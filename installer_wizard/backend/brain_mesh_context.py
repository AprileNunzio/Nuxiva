from __future__ import annotations

from typing import Any

from mesh_provisioner import MeshStateLedger, mesh_ledger
from node_calibration import get_node_calibrations
from node_hardware import get_node_hardware

PROTECTED_PIN_ROLES = {"estop", "estop_nc", "reset", "boot"}


def _vitals_for(node_id: str, ledger: Any) -> dict[str, Any]:
    try:
        from mesh_sync import MeshSyncStore
        return MeshSyncStore(ledger=ledger).get_remote_vitals(node_id) or {}
    except Exception:
        return {}


def _vitals_text(v: dict[str, Any]) -> str:
    bits: list[str] = []
    bat = v.get("battery") or {}
    if isinstance(bat, dict) and bat.get("percent") is not None:
        bits.append(f"battery={bat['percent']}%" + ("(charging)" if bat.get("charging") else ""))
    if v.get("temp_c") is not None:
        bits.append(f"temp={v['temp_c']}C")
    hum = (v.get("environment") or {}).get("humidity_percent")
    if hum is not None:
        bits.append(f"humidity={hum}%")
    refl = (v.get("reflexes") or {}).get("active") or []
    if refl:
        bits.append("reflexes=" + ",".join(refl))
    return "vitals[" + " ".join(bits) + "]"


def build_mesh_brain_context(*, ledger: MeshStateLedger | None = None) -> dict[str, Any]:
    """Compile live active mesh nodes, role prompts, pinouts, and calibrations for the Brain LLM (e.g. Gemma 4)."""
    active_ledger = ledger or mesh_ledger
    chain = active_ledger.verify_chain()
    registry = active_ledger.node_registry_state()

    compiled_nodes: list[dict[str, Any]] = []
    prompt_lines: list[str] = ["Active Nuxiva Mesh Nodes (verified on ledger):"]
    tools: list[dict[str, Any]] = []

    for node_id, meta in sorted(registry.items()):
        if meta.get("revoked"):
            continue
        hw = get_node_hardware(node_id, ledger=active_ledger)
        cals = get_node_calibrations(node_id, ledger=active_ledger)
        scopes = list(meta.get("scopes") or [])

        controllable_pins = [
            p for p in (hw.get("pinout") or [])
            if p.get("bus") in ("gpio_out", "pwm") and str(p.get("role", "")).lower() not in PROTECTED_PIN_ROLES
        ]

        entry = {
            "node_id": node_id,
            "display_name": hw.get("display_name") or meta.get("display_name") or node_id,
            "aliases": hw.get("aliases") or meta.get("aliases") or [],
            "room": hw.get("room") or meta.get("room") or "",
            "embodiment_id": hw.get("embodiment_id") or meta.get("embodiment_id") or "",
            "tier": meta.get("tier", 1),
            "scopes": scopes,
            "role_prompt": hw.get("role_prompt") or "",
            "nearby_objects": hw.get("nearby_objects") or meta.get("nearby_objects") or [],
            "links": hw.get("links") or [],
            "pinout": hw.get("pinout") or [],
            "calibrations": {k: {"passed": bool(v.get("passed")), "calibrated_at": v.get("calibrated_at")} for k, v in cals.items()},
        }
        vit = _vitals_for(node_id, active_ledger)
        if vit:
            entry["vitals"] = vit
        compiled_nodes.append(entry)

        desc_parts = [f"- {entry['display_name']} (id={node_id}, embodiment={entry['embodiment_id']}, tier={entry['tier']})"]
        if entry["room"]:
            desc_parts.append(f"room={entry['room']}")
        if entry["nearby_objects"]:
            desc_parts.append(f"nearby={','.join(entry['nearby_objects'])}")
        if entry["role_prompt"]:
            desc_parts.append(f"role=\"{entry['role_prompt']}\"")
        if entry["calibrations"]:
            desc_parts.append("calibrated=" + ",".join(sorted(entry["calibrations"])))
        if vit:
            desc_parts.append(_vitals_text(vit))
        prompt_lines.append(" | ".join(desc_parts))

        if "*" in scopes or "actuators.bounded" in scopes:
            tools.append({
                "name": "dispatch_robot_task",
                "target": entry["display_name"],
                "node_id": node_id,
                "actions": ["fetch_item", "home"],
                "calibrated": "hand_eye" in cals and "joints_homing" in cals,
            })
        if controllable_pins:
            tools.append({
                "name": "set_node_pin",
                "target": entry["display_name"],
                "node_id": node_id,
                "pins": [{"pin": p["pin"], "label": p["label"], "bus": p["bus"]} for p in controllable_pins],
            })

    return {
        "ledger_valid": chain["valid"],
        "ledger_head": chain["head_hash"],
        "node_count": len(compiled_nodes),
        "nodes": compiled_nodes,
        "tools": tools,
        "system_context": "\n".join(prompt_lines),
    }
