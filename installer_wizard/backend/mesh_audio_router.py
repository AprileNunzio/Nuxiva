"""Selects the most powerful compute server in the Nuxiva mesh for direct satellite microphone streaming."""

from __future__ import annotations

import os
from typing import Any

COMPUTE_TYPES = frozenset({"compute", "server", "desktop", "core", "host"})


def _num(val: Any, default: float = 0.0) -> float:
    if isinstance(val, (int, float)) and not isinstance(val, bool):
        return float(val)
    return default


def score_compute_node(node: dict[str, Any]) -> float:
    """Rank an online compute node by GPU, RAM, CPU cores, load, and latency."""
    if not node.get("online", False):
        return -1.0
    node_type = str(node.get("type") or "").strip().lower()
    if node_type not in COMPUTE_TYPES:
        return -1.0

    tel = node.get("telemetry") if isinstance(node.get("telemetry"), dict) else {}
    gpu_name = str(tel.get("gpu_name") or "").strip().lower()
    ram_gb = _num(tel.get("ram_total_gb"), 4.0)
    cores = _num(tel.get("cpu_cores"), 2.0)
    cpu_pct = _num(tel.get("cpu_percent"), 20.0)
    ping_ms = _num(tel.get("ping_ms"), 0.0)

    score = ram_gb * 12.0 + cores * 15.0
    if gpu_name and gpu_name not in ("none", "null"):
        score += 500.0
        if "nvidia" in gpu_name or "rtx" in gpu_name or "cuda" in gpu_name:
            score += 200.0
    score -= cpu_pct * 1.5
    score -= ping_ms * 0.5
    return round(max(0.0, score), 2)


def _ws_url(ip: str, *, tls: bool) -> str:
    scheme = "wss" if tls else "ws"
    port = int(os.environ.get("NUXIVA_HTTPS_PORT", "8443")) if tls else int(os.environ.get("NUXIVA_HTTP_PORT", "8080"))
    return f"{scheme}://{ip}:{port}/ws/ear"


def select_best_ear_server(topology: dict[str, Any], *, prefer_tls: bool = True) -> dict[str, Any]:
    """Return the strongest compute server in the mesh for direct satellite/ESP32 mic streaming."""
    nodes = topology.get("nodes") if isinstance(topology, dict) else []
    ranked: list[dict[str, Any]] = []
    for node in nodes or []:
        if not isinstance(node, dict):
            continue
        score = score_compute_node(node)
        if score < 0:
            continue
        ip = str(node.get("ip") or "127.0.0.1").strip()
        ranked.append({
            "node_id": str(node.get("id") or ""),
            "name": str(node.get("name") or node.get("id") or ""),
            "ip": ip,
            "score": score,
            "ws_url": _ws_url(ip, tls=prefer_tls),
            "ws_url_plain": _ws_url(ip, tls=False),
            "ws_url_tls": _ws_url(ip, tls=True),
        })

    ranked.sort(key=lambda item: (-item["score"], item["node_id"]))
    best = ranked[0] if ranked else {
        "node_id": "local",
        "name": "local",
        "ip": "127.0.0.1",
        "score": 0.0,
        "ws_url": _ws_url("127.0.0.1", tls=prefer_tls),
        "ws_url_plain": _ws_url("127.0.0.1", tls=False),
        "ws_url_tls": _ws_url("127.0.0.1", tls=True),
    }
    return {
        "target": best,
        "fallbacks": ranked[1:4],
        "mesh_mode": "direct_pcm_ws",
        "sample_rate": 16000,
        "channels": 1,
        "format": "pcm_s16le",
    }
