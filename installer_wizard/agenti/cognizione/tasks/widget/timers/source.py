import time

HOUSEHOLD = "casa"


def _ring(item: dict) -> None:
    from agenti.desktop.desk import desk
    from state import store
    label = item["label"]
    store.event("INFO", f"Timer finito: {label}" if label else "Timer finito", "timers")
    desk.show("notice", {"icon": "⏱", "title": label or "Timer", "text": "Tempo scaduto", "level": "warn",
                         "speak": f"Il timer {label} è finito" if label else "Il timer è finito"},
              key=f"timer:{item['id']}", ttl=60, owner=item.get("owner"))


def payload(items: list[dict]) -> dict:
    return {"level": "ring" if any(t["done"] for t in items) else "run",
            "timers": [{"id": t["id"], "label": t["label"], "start": round(t["start"], 2), "end": round(t["end"], 2), "done": t["done"]}
                       for t in items]}


def publish(items: list[dict]) -> None:
    from agenti.desktop.desk import desk
    groups: dict[str | None, list[dict]] = {}
    for item in items:
        groups.setdefault(item.get("owner"), []).append(item)
    wanted = {f"timers:{owner or HOUSEHOLD}": (owner, group) for owner, group in groups.items()}
    for key in [k for k, i in list(desk.instances.items()) if i.get("id") == "timers" and k.startswith("timers:") and k not in wanted]:
        desk.hide(key=key)
    for key, (owner, group) in wanted.items():
        data = payload(group)
        current = desk.instances.get(key)
        if not current or current.get("data") != data:
            desk.show("timers", data, key=key, ttl=0, owner=owner)


def source() -> dict | None:
    from agenti.tasks.timers import timers
    items, rang = timers.tick(time.time())
    for item in rang:
        _ring(item)
    publish(items)
    return None
