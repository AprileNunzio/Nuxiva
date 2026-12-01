import time

MAX_NODES = 24
TYPE_ICON = {"satellite": "mic", "desktop": "cpu", "display": "video", "server": "server", "esp32": "chip", "android": "phone",
             "ios": "phone", "sensor": "gauge", "other": "network"}
METRICS = ("cpu", "ram", "gpu", "disk", "temp", "battery")


def _row(node: dict, now: float) -> dict:
    metrics = node.get("metrics") if isinstance(node.get("metrics"), dict) else {}
    running = ((node.get("compute") or {}).get("ollama") or {}).get("running") or []
    return {"id": str(node.get("id", ""))[:40], "name": str(node.get("name") or node.get("hostname") or "")[:40],
            "type": node.get("type") if node.get("type") in TYPE_ICON else "other", "online": bool(node.get("online")),
            "metrics": {k: round(float(metrics[k]), 1) for k in METRICS if isinstance(metrics.get(k), (int, float))},
            "version": str(node.get("version") or "")[:24], "ip": str(node.get("ip") or "")[:45],
            "seen": round(float(node.get("last_seen") or 0), 1), "age": round(max(0.0, now - float(node.get("last_seen") or 0)), 1),
            "models": [str(m.get("name") if isinstance(m, dict) else m)[:40] for m in running[:3]]}


def source() -> dict | None:
    from agenti.nodes.registry import registry
    nodes = registry.listing()
    if not nodes:
        return None
    now = time.time()
    rows = [_row(n, now) for n in nodes[:MAX_NODES]]
    online = sum(1 for n in nodes if n.get("online"))
    return {"level": "calm" if online == len(nodes) else "alert", "online": online, "total": len(nodes), "nodes": rows}
