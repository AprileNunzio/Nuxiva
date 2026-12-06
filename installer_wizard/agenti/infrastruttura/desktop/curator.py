import time
import zlib
from datetime import datetime
from typing import Callable, Iterable

from agenti.desktop.novelty import AUTO_CAP

MIN_SHOW = 15.0
PREEMPT = 25.0
FATIGUE_STEP = 4.0
FATIGUE_MAX = 16.0
COOLDOWN_BASE = 1.5
COOLDOWN_GROWTH_CAP = 4
STATE_CAP = 512
DWELL_MIN, DWELL_MAX = 10, 600

DWELL = {"conversation": 60, "personal": 50, "home": 45, "work": 60, "media": 90, "info": 40, "system": 30, "ambient": 150}

WINDOWS = {
    "info": ((6, 10, 12.0), (18, 22, 8.0), (23, 5, -15.0)),
    "work": ((8, 18, 12.0), (19, 7, -12.0)),
    "media": ((17, 24, 8.0), (1, 6, -10.0)),
    "home": ((17, 23, 6.0), (0, 5, -8.0)),
    "personal": ((6, 9, 6.0), (18, 22, 6.0)),
    "ambient": ((22, 6, 10.0),),
    "conversation": ((7, 22, 4.0),),
}

URGENCY = {"critical": 25.0, "alert": 20.0, "warn": 10.0, "watch": 6.0}
NEW_BONUS = 10.0
PRESENT_BONUS = 6.0
ALONE_PENALTY = 6.0
ALONE_AMBIENT_BONUS = 10.0


def within(hour: int, start: int, end: int) -> bool:
    if start == end:
        return True
    return start <= hour < end if start < end else hour >= start or hour < end


def audience(presence) -> dict:
    people = presence.get("people") if isinstance(presence, dict) else None
    sensing = isinstance(presence, dict) and presence.get("status") == "ok" and isinstance(people, list)
    return {"sensing": sensing, "present": len(people) if sensing else 0}


def clean_dwell(value) -> int | None:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None
    return max(DWELL_MIN, min(DWELL_MAX, int(value)))


def clean_hours(value) -> list[int] | None:
    if not isinstance(value, (list, tuple)) or len(value) != 2:
        return None
    if any(isinstance(v, bool) or not isinstance(v, int) or not 0 <= v <= 24 for v in value):
        return None
    return [value[0] % 24, value[1] % 24 if value[1] != 24 else 0]


class Curator:
    def __init__(self, clock: Callable[[], float] = time.time, hour: Callable[[], int] | None = None, cap: int = AUTO_CAP) -> None:
        self._clock = clock
        self._hour = hour or (lambda: datetime.now().hour)
        self.cap = cap
        self.slots: dict[str, dict] = {}
        self.rest: dict[str, float] = {}
        self.turns: dict[str, int] = {}
        self.seen: dict[str, str] = {}
        self.ended: dict[str, float] = {}

    def dwell(self, item: dict) -> float:
        base = clean_dwell(item.get("dwell")) or DWELL.get(item.get("category", "info"), 40)
        return base * (90 + zlib.crc32(item["key"].encode("utf-8")) % 21) / 100

    def allowed(self, item: dict) -> bool:
        hours = clean_hours(item.get("hours"))
        return hours is None or within(self._hour(), hours[0], hours[1])

    def when(self, item: dict) -> float:
        hour = self._hour()
        return sum(bonus for start, end, bonus in WINDOWS.get(item.get("category", "info"), ()) if within(hour, start, end))

    @staticmethod
    def who(item: dict, context: dict) -> float:
        if not context.get("sensing"):
            return 0.0
        category = item.get("category", "info")
        if context.get("present", 0) > 0:
            return PRESENT_BONUS if category in ("personal", "work", "conversation") else 0.0
        return ALONE_AMBIENT_BONUS if category == "ambient" else -ALONE_PENALTY

    @staticmethod
    def why(item: dict, fresh: bool) -> float:
        data = item.get("data")
        level = data.get("level") if isinstance(data, dict) else None
        urgency = URGENCY.get(level, 0.0) if isinstance(level, str) else 0.0
        return urgency + (NEW_BONUS if fresh else 0.0)

    def score(self, item: dict, context: dict) -> float:
        key = item["key"]
        fresh = key not in self.seen
        fatigue = min(FATIGUE_MAX, self.turns.get(key, 0) * FATIGUE_STEP)
        base = item.get("rank", item.get("priority", 0))
        return base + self.when(item) + self.who(item, context) + self.why(item, fresh) - fatigue

    def _start(self, item: dict, signature: str, now: float) -> None:
        self.slots[item["key"]] = {"since": now, "until": now + self.dwell(item), "item": item["id"]}
        self.seen[item["key"]] = signature

    def _finish(self, key: str, item: dict | None, now: float) -> None:
        self.slots.pop(key, None)
        turns = self.turns.get(key, 0) + 1
        self.turns[key] = turns
        length = self.dwell(item) if item else DWELL_MIN
        self.rest[key] = now + length * COOLDOWN_BASE * min(COOLDOWN_GROWTH_CAP, turns)
        self.ended[key] = now

    def _prune(self) -> None:
        for table in (self.rest, self.turns, self.seen, self.ended):
            while len(table) > STATE_CAP:
                table.pop(next(iter(table)))

    def expired(self, now: float | None = None) -> bool:
        now = self._clock() if now is None else now
        return any(slot["until"] <= now for slot in self.slots.values())

    def select(self, items: Iterable[dict], context: dict, signature: Callable[[dict], str]) -> list[dict]:
        now = self._clock()
        pool, seen_sigs = [], set()
        for item in sorted(items, key=lambda i: -i.get("rank", i.get("priority", 0))):
            sig = (item.get("category"), signature(item.get("data"))) if item.get("data") else None
            if not self.allowed(item) or (sig is not None and sig in seen_sigs and item["key"] not in self.slots):
                continue
            if sig is not None:
                seen_sigs.add(sig)
            pool.append(item)
        by_key = {i["key"]: i for i in pool}
        for key in [k for k in self.slots if k not in by_key]:
            self.slots.pop(key)
        sigs = {i["key"]: signature(i.get("data")) for i in pool}

        def waiting() -> list[dict]:
            ready = [i for i in pool if i["key"] not in self.slots
                     and (self.rest.get(i["key"], 0.0) <= now or (i["key"] in self.seen and self.seen[i["key"]] != sigs[i["key"]]))]
            return sorted(ready, key=lambda i: (-self.score(i, context), self.ended.get(i["key"], 0.0)))

        queue = waiting()
        for key in sorted((k for k, s in self.slots.items() if s["until"] <= now), key=lambda k: self.slots[k]["until"]):
            if queue:
                self._finish(key, by_key[key], now)
                nxt = queue.pop(0)
                self._start(nxt, sigs[nxt["key"]], now)
            else:
                self.slots[key]["until"] = now + self.dwell(by_key[key])
        queue = waiting()
        while len(self.slots) < self.cap and queue:
            nxt = queue.pop(0)
            self._start(nxt, sigs[nxt["key"]], now)
        queue = waiting()
        if queue and self.slots:
            weakest = min(self.slots, key=lambda k: self.score(by_key[k], context))
            if (self.score(queue[0], context) - self.score(by_key[weakest], context) >= PREEMPT
                    and now - self.slots[weakest]["since"] >= MIN_SHOW):
                self._finish(weakest, by_key[weakest], now)
                self._start(queue[0], sigs[queue[0]["key"]], now)
        self._prune()
        shown = sorted(self.slots, key=lambda k: self.slots[k]["since"])
        return [by_key[k] for k in shown]

    def view(self) -> list[dict]:
        now = self._clock()
        return [{"key": k, "id": s["item"], "remaining": max(0, round(s["until"] - now))} for k, s in self.slots.items()]
