"""Remembers how each known person dresses, day by day, in that person's private memory."""
import logging
import time

from agenti.people import people

log = logging.getLogger("nuxiva.people.attire")
KEY = "attire_traits"
MIN_CONFIDENCE = 0.6
MIN_GAP = 60.0
KEEP_DAYS = 90
COLORS = frozenset({"black", "white", "grey", "red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink",
                    "brown"})


class AttireMemory:
    def __init__(self) -> None:
        self.seen: dict[str, float] = {}

    def ingest(self, visible: list, now: float | None = None) -> list[str]:
        now = now or time.time()
        saved = []
        for p in visible:
            slug, attire = p.get("slug"), p.get("attire")
            if not p.get("known") or not slug or not isinstance(attire, dict):
                continue
            if (p.get("liveness") or {}).get("state") == "spoof":
                continue
            color = attire.get("color")
            try:
                confidence = float(attire.get("confidence") or 0.0)
            except (TypeError, ValueError):
                continue
            if color not in COLORS or confidence < MIN_CONFIDENCE or now - self.seen.get(slug, 0.0) < MIN_GAP:
                continue
            self.seen[slug] = now
            if self._record(str(slug), color, now):
                saved.append(slug)
        return saved

    @staticmethod
    def _record(slug: str, color: str, now: float) -> bool:
        day = time.strftime("%Y-%m-%d", time.localtime(now))
        with people._lock:
            profile = people.load(slug)
            if profile is None or not profile.get("consent", True):
                return False
            data = profile.get(KEY) if isinstance(profile.get(KEY), dict) else {}
            days = {d: v for d, v in (data.get("days") or {}).items() if isinstance(v, dict)}
            counts = days.setdefault(day, {})
            counts[color] = int(counts.get(color, 0)) + 1
            profile[KEY] = {"days": dict(sorted(days.items())[-KEEP_DAYS:]), "last": {"color": color, "at": now}}
            people.save(profile)
        return True

    @staticmethod
    def view(slug: str) -> dict:
        profile = people.load(slug)
        if profile is None:
            raise KeyError(slug)
        data = profile.get(KEY) if isinstance(profile.get(KEY), dict) else {}
        days = data.get("days") or {}
        totals: dict[str, int] = {}
        for counts in days.values():
            for color, n in counts.items():
                totals[color] = totals.get(color, 0) + int(n)
        favourite = max(totals, key=totals.get) if totals else None
        daily = [{"day": d, "color": max(c, key=c.get)} for d, c in sorted(days.items(), reverse=True) if c][:30]
        return {"last": data.get("last"), "favourite": favourite, "colors": totals, "days": daily}

    def forget_person(self, slug: str) -> None:
        self.seen.pop(slug, None)


memory = AttireMemory()
