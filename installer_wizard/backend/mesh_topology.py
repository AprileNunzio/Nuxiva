from __future__ import annotations

import time
from typing import Any, Callable, Dict, Iterable, List, Optional

from agenti.nodes import telemetry as node_telemetry

PAIRED_KIND = {
    "server": "compute",
    "desktop": "compute",
    "satellite": "satellite",
    "display": "satellite",
    "esp32": "micro",
    "sensor": "micro",
    "android": "mobile",
    "ios": "mobile",
    "other": "satellite",
}


def paired_nodes() -> List[Dict[str, Any]]:
    from agenti.nodes.registry import registry

    return registry.listing()


def paired_source() -> Callable[[], List[Dict[str, Any]]]:
    return paired_nodes


def _number(value: Any) -> Optional[float]:
    return float(value) if isinstance(value, (int, float)) and not isinstance(value, bool) else None


def _vitals_telemetry(node_id: str, *, is_local: bool = False) -> Dict[str, Any]:
    try:
        if is_local:
            from node_vitals import scan_node_vitals
            vitals = scan_node_vitals()
        else:
            from mesh_sync import MeshSyncStore
            vitals = MeshSyncStore().get_remote_vitals(node_id) or {}
    except Exception:
        return {}
    if not isinstance(vitals, dict):
        return {}
    out: Dict[str, Any] = {}
    bat = vitals.get("battery")
    if isinstance(bat, dict):
        if _number(bat.get("percent")) is not None:
            out["battery_percent"] = _number(bat.get("percent"))
        if bat.get("charging") is not None:
            out["charging"] = bool(bat.get("charging"))
    if _number(vitals.get("temp_c")) is not None:
        out["temp_c"] = _number(vitals.get("temp_c"))
    env = vitals.get("environment")
    if isinstance(env, dict):
        if _number(env.get("humidity_percent")) is not None:
            out["humidity_percent"] = _number(env.get("humidity_percent"))
        if _number(env.get("pressure_hpa")) is not None:
            out["pressure_hpa"] = _number(env.get("pressure_hpa"))
        if _number(env.get("ambient_temp_c")) is not None:
            out["ambient_temp_c"] = _number(env.get("ambient_temp_c"))
    return out


def _paired_view(node: Dict[str, Any], mesh: Any, parent: Optional[str]) -> Dict[str, Any]:
    hardware = node.get("hardware") if isinstance(node.get("hardware"), dict) else {}
    metrics = node.get("metrics") if isinstance(node.get("metrics"), dict) else {}
    vitals = _vitals_telemetry(node["id"], is_local=False)
    ram_total = _number(hardware.get("ram_gb"))
    ram_percent = _number(metrics.get("ram"))
    last_seen = _number(node.get("last_seen")) or None
    name = mesh.display_name(node["id"], node.get("name"))
    telemetry = {
        "node_id": node["id"],
        "name": name,
        "cpu_percent": _number(metrics.get("cpu")),
        "ram_total_gb": ram_total,
        "ram_used_gb": round(ram_total * ram_percent / 100, 1) if ram_total and ram_percent is not None else None,
        "temp_c": _number(metrics.get("temp")) if _number(metrics.get("temp")) is not None else vitals.get("temp_c"),
        "uptime_s": _number(metrics.get("uptime")),
        "cpu_cores": _number(hardware.get("cores")),
        "gpu_name": hardware.get("gpu") or None,
        "gpu_percent": _number(metrics.get("gpu")),
        "os": hardware.get("os") or None,
        "power_watts": _number(metrics.get("power_w")),
        "ping_ms": _number(metrics.get("rtt_ms")),
        "tx_kbps": _number(metrics.get("tx_kbps")),
        "rx_kbps": _number(metrics.get("rx_kbps")),
        "battery_percent": _number(metrics.get("battery")) if _number(metrics.get("battery")) is not None else vitals.get("battery_percent"),
        "charging": (None if metrics.get("charging") is None else bool(metrics.get("charging"))) if metrics.get("charging") is not None else vitals.get("charging"),
        "humidity_percent": _number(metrics.get("humidity")) if _number(metrics.get("humidity")) is not None else vitals.get("humidity_percent"),
        "pressure_hpa": _number(metrics.get("pressure_hpa")) if _number(metrics.get("pressure_hpa")) is not None else vitals.get("pressure_hpa"),
        "ambient_temp_c": _number(metrics.get("ambient_temp")) if _number(metrics.get("ambient_temp")) is not None else vitals.get("ambient_temp_c"),
        "disk_percent": _number(metrics.get("disk")),
        "last_updated": last_seen,
    }
    return {
        "id": node["id"],
        "name": name,
        "tier": node.get("type_label"),
        "type": PAIRED_KIND.get(node.get("type"), "satellite"),
        "ip": node.get("ip"),
        "parent_id": parent,
        "online": bool(node.get("online")),
        "source": "paired",
        "room": node.get("room") or None,
        "telemetry": telemetry,
        "proximity": node.get("proximity") or {},
    }


def _merge(existing: Optional[Dict[str, Any]], incoming: Dict[str, Any]) -> Dict[str, Any]:
    if existing is None:
        return incoming
    telemetry = dict(existing.get("telemetry") or {})
    telemetry.update({k: v for k, v in incoming["telemetry"].items() if v is not None})
    return {**existing, **{k: v for k, v in incoming.items() if v is not None}, "telemetry": telemetry}


def known_node_ids(mesh: Any, paired: Iterable[Dict[str, Any]]) -> set:
    return {mesh.node_id, *mesh.peers.keys(), *(n["id"] for n in paired)}


def compose_topology(mesh: Any, paired: Iterable[Dict[str, Any]]) -> Dict[str, Any]:
    state = mesh.get_mesh_canvas_state()
    paired_list = list(paired)
    nodes: Dict[str, Dict[str, Any]] = {node["id"]: node for node in state["nodes"]}
    known = set(nodes) | {n["id"] for n in paired_list}
    for node in paired_list:
        parent = mesh.resolve_parent(node["id"], mesh.node_id, known)
        nodes[node["id"]] = _merge(nodes.get(node["id"]), _paired_view(node, mesh, parent))
    local = nodes.get(mesh.node_id)
    if local is not None:
        local["online"] = True
        local["source"] = "local"
        local_tel = dict(local.get("telemetry") or {})
        for k, v in _vitals_telemetry(mesh.node_id, is_local=True).items():
            if local_tel.get(k) is None:
                local_tel[k] = v
        local["telemetry"] = local_tel
    listing = [{"id": n["id"], "online": n.get("online"), "proximity": n.get("proximity")} for n in paired_list]
    links = [
        {"source": node.get("parent_id") or "virtual-core", "target": node_id}
        for node_id, node in nodes.items()
        if node_id != mesh.node_id
    ]
    return {"nodes": list(nodes.values()), "links": links, "nearest": node_telemetry.nearest(listing), "timestamp": time.time()}
