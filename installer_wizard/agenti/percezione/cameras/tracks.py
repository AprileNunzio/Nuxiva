import threading
import time
from collections import defaultdict, deque

from agenti.cameras import detect, events

MAX_OBS = 60
WINDOW_S = 12.0
COOLDOWN_S = 90.0
PARK_S = 20.0
RING_FRESH_S = 60.0
PERSON_KINDS = ("person", "motion")
_lock = threading.Lock()
_obs: dict[str, dict[str, deque]] = defaultdict(lambda: defaultdict(lambda: deque(maxlen=MAX_OBS)))
_last: dict[tuple[str, str], float] = {}
_rang = 0.0


def feed(source: str, kind: str, box: tuple[float, float, float, float], at: float | None = None) -> None:
    x, y, w, h = box
    if not (0.0 <= x <= 1.0 and 0.0 <= y <= 1.0 and 0.0 < w <= 1.0 and 0.0 < h <= 1.0 and x + w <= 1.001 and y + h <= 1.001):
        return
    stamp = at if at is not None else time.time()
    with _lock:
        _obs[source][kind].append({"t_ms": int(stamp * 1000), "bbox": {"x": x, "y": y, "w": w, "h": h}})


def recent(source: str, kinds: tuple[str, ...], now: float) -> list[dict]:
    floor = int((now - WINDOW_S) * 1000)
    with _lock:
        rows = [o for k in kinds for o in _obs[source][k] if o["t_ms"] >= floor]
    return sorted(rows, key=lambda o: o["t_ms"])


def cooled(source: str, label: str, now: float) -> bool:
    if now - _last.get((source, label), 0.0) < COOLDOWN_S:
        return False
    _last[(source, label)] = now
    return True


def open_widget(row: dict, label: str) -> None:
    from agenti.desktop.desk import desk
    desk.show("live_cam", {"source": row["id"], "name": row["name"], "door": True}, key=f"live:{row['id']}", priority=90, ttl=120)
    desk.show("notice", {"icon": "🔔", "title": label[:60], "text": row["name"][:80]}, key=f"visitor:{row['id']}", ttl=60)


def visitor(row: dict, opts: dict, now: float | None = None) -> bool:
    now = now if now is not None else time.time()
    if not cooled(row["id"], "visitor", now):
        return False
    events.add("visitor", row["id"], row["name"], f"Qualcuno al citofono: {row['name']}")
    if opts.get("auto_widget", True):
        open_widget(row, "Visitatore")
    return True


def ring(at: float, now: float | None = None) -> int:
    """The doorbell was pressed: show every camera that watches a doorbell, once for each ring."""
    global _rang
    now = now if now is not None else time.time()
    if at <= _rang or now - at > RING_FRESH_S:
        return 0
    _rang = at
    from agenti.cameras import live, options
    saved, opened = options.read(), 0
    for row in live.all_rows():
        opts = saved.get(row["id"]) or {}
        if len(opts.get("visitor_zone", [])) >= 3 and opts.get("auto_widget", True):
            open_widget(row, "Suonano alla porta")
            opened += 1
    return opened


def evaluate(row: dict, opts: dict, now: float | None = None) -> list[str]:
    now = now if now is not None else time.time()
    found = []
    if len(opts.get("visitor_zone", [])) >= 3:
        obs = recent(row["id"], PERSON_KINDS, now)
        if len(obs) >= 3 and detect.approach(obs, opts["visitor_zone"]) and cooled(row["id"], "visitor", now):
            events.add("visitor", row["id"], row["name"], f"Qualcuno si avvicina: {row['name']}")
            found.append("visitor")
    if len(opts.get("gate_zone", [])) >= 3:
        obs = recent(row["id"], ("vehicle",), now)
        if len(obs) >= 3 and detect.parked(obs, opts["gate_zone"], int(PARK_S * 1000)) and cooled(row["id"], "parked", now):
            events.add("parked", row["id"], row["name"], f"Auto ferma al cancello: {row['name']}")
            found.append("parked")
    if found and opts.get("auto_widget", True):
        open_widget(row, "Visitatore" if "visitor" in found else "Auto al cancello")
    return found
