import time

DUE = 300.0
MAX_ITEMS = 6


def _ring(item: dict) -> None:
    from agenti.desktop.desk import desk
    from state import store
    store.event("INFO", "Promemoria scaduto", "reminders")
    desk.show("notice", {"icon": "⏰", "title": item["text"], "text": item.get("where") or "", "level": "warn",
                         "speak": f"Promemoria: {item['text']}"}, key=f"reminder:{item['id']}", ttl=120)


def _present() -> set[str]:
    from agenti.people import identity
    return {p["slug"] for p in identity.present()}


def source() -> dict | None:
    from agenti.tasks.reminders import reminders
    now = time.time()
    shown, rang = reminders.tick(now)
    for item in rang:
        _ring(item)
    here = _present() if any(r["owner"] for r in shown) else set()
    mine = [r for r in shown if not r["owner"] or r["owner"] in here][:MAX_ITEMS]
    if not mine:
        return None
    first, rest = mine[0], mine[1:]
    return {"level": "due" if first["at"] - now <= DUE else "ahead", "text": first["text"], "at": round(first["at"], 1),
            "where": first["where"], "items": [{"text": r["text"], "at": round(r["at"], 1), "where": r["where"]} for r in rest]}
