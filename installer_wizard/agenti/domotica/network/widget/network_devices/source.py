import time

WINDOW = 900.0
MAX_PORTS = 12


def source() -> dict | None:
    from agenti.network.explorer import explorer
    now = time.time()
    fresh = [d for d in list(explorer.devices.values())
             if not d.get("trusted") and d.get("mac") != "self" and now - float(d.get("first_seen") or 0) < WINDOW]
    if not fresh:
        return None
    d = max(fresh, key=lambda x: float(x.get("first_seen") or 0))
    ports = [p.get("port") if isinstance(p, dict) else p for p in (d.get("ports") or [])[:MAX_PORTS]]
    return {"name": str(explorer.label(d))[:60], "hostname": str(d.get("hostname") or "")[:60], "ip": str(d.get("ip") or "")[:45],
            "mac": str(d.get("mac") or "")[:17], "vendor": str(d.get("vendor") or "")[:60], "type": str(d.get("type") or "")[:30],
            "level": "alert", "known": False, "first_seen": round(float(d.get("first_seen") or now), 1),
            "ports": [p for p in ports if isinstance(p, int) and 0 < p < 65536], "others": max(0, len(fresh) - 1)}
