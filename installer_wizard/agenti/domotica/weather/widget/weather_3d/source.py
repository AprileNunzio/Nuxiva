from agenti.weather import latest


def source() -> dict | None:
    data = latest.payload()
    cur = data.get("current") if isinstance(data, dict) else None
    if not isinstance(cur, dict) or not cur.get("icon"):
        return None
    return {"icon": str(cur["icon"]), "temp": cur.get("temp", cur.get("temperature")), "place": str(data.get("location") or "")[:40]}
