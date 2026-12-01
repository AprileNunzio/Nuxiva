import time


def _ring(item: dict) -> None:
    from agenti.desktop.desk import desk
    from state import store
    label = item["label"]
    store.event("INFO", f"Timer finito: {label}" if label else "Timer finito", "timers")
    desk.show("notice", {"icon": "⏱", "title": label or "Timer", "text": "Tempo scaduto", "level": "warn",
                         "speak": f"Il timer {label} è finito" if label else "Il timer è finito"}, key=f"timer:{item['id']}", ttl=60)


def source() -> dict | None:
    from agenti.tasks.timers import timers
    items, rang = timers.tick(time.time())
    for item in rang:
        _ring(item)
    if not items:
        return None
    return {"level": "ring" if any(t["done"] for t in items) else "run",
            "timers": [{"id": t["id"], "label": t["label"], "start": round(t["start"], 2), "end": round(t["end"], 2), "done": t["done"]}
                       for t in items]}
