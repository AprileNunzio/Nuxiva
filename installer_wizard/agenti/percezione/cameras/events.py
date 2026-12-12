import time

from agenti.cameras import options

RING = 200
items: list[dict] = []


def enabled(kind: str, source: str) -> bool:
    if kind not in options.DETECTORS or not options.SOURCE_RE.match(source or ""):
        return True
    return kind in options.get(source).get("detectors", options.DETECTORS)


def add(kind: str, source: str, name: str, text: str) -> dict:
    entry = {"at": time.time(), "kind": kind, "source": source, "name": name, "text": text}
    if not enabled(kind, source):
        return entry
    items.append(entry)
    del items[:-RING]
    try:
        from nuxiva_bus import BusError, nuxiva_bus
        nuxiva_bus.publish(f"camera.event.{kind if kind.isalnum() else 'other'}", entry, origin="cameras")
    except (ImportError, BusError):
        pass
    from agenti.cameras import nvr_engine, scene
    nvr_engine.note_event(entry)
    scene.ingest_async(entry)
    from agenti.cameras import diary
    diary.schedule(entry)
    return entry


def recent(limit: int = 100, source: str = "") -> list[dict]:
    rows = [e for e in items if not source or e["source"] == source]
    return list(reversed(rows[-limit:]))


def clear() -> None:
    items.clear()
