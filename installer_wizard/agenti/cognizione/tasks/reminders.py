import re
import secrets
import threading
import time
from datetime import date, datetime

from config import STATE_DIR
from sealed import SealedFile

from agenti.people import private_store

FILE = STATE_DIR / "reminders.sealed"
MAX_ITEMS = 64
MAX_AHEAD = 366 * 86400
LEAD = 3600.0
GRACE = 1200.0
TEXT = 160
_CONTROL = re.compile(r"[\x00-\x1f\x7f]")
_CLOCK = re.compile(r"^\s*([01]?\d|2[0-3])[:.]([0-5]\d)\s*$")


def clean_text(raw, limit: int = TEXT) -> str:
    return " ".join(_CONTROL.sub(" ", str(raw or "")).split())[:limit]


def parse_when(raw: str, now: float | None = None) -> float:
    now = time.time() if now is None else now
    text = clean_text(raw, 80)
    if not text:
        raise ValueError("reminder.when")
    try:
        moment = datetime.fromisoformat(text)
        return (moment if moment.tzinfo else moment.astimezone()).timestamp()
    except ValueError:
        pass
    today = date.fromtimestamp(now)
    clock = _CLOCK.match(text)
    if clock:
        at = datetime(today.year, today.month, today.day, int(clock[1]), int(clock[2])).timestamp()
        return at if at > now else at + 86400
    from agenti.google.timeparse import parse_day, parse_time
    day, _ = parse_day(text, today)
    hm, _ = parse_time(text)
    if hm is None:
        raise ValueError("reminder.when")
    target = datetime.combine(day or today, datetime.min.time()).replace(hour=hm[0], minute=hm[1]).timestamp()
    return target if target > now or day else target + 86400


class Reminders:
    def __init__(self, store: SealedFile | None = None) -> None:
        self._lock = threading.Lock()
        self._store = store
        self._items: dict[str, dict] | None = None

    def _file(self) -> SealedFile:
        if self._store is None:
            self._store = SealedFile(FILE, private_store.KEY_FILE)
        return self._store

    def _load(self) -> dict[str, dict]:
        if self._items is None:
            raw = self._file().load()
            self._items = {k: v for k, v in (raw.get("items") or {}).items() if isinstance(v, dict) and isinstance(v.get("at"), (int, float))}
        return self._items

    def _save(self) -> None:
        self._file().save({"items": self._items or {}})

    def add(self, text: str, at: float, owner: str = "", where: str = "", now: float | None = None) -> dict:
        now = time.time() if now is None else now
        text = clean_text(text)
        if not text:
            raise ValueError("reminder.text")
        if not now - 60 <= at <= now + MAX_AHEAD:
            raise ValueError("reminder.when")
        with self._lock:
            items = self._load()
            if len(items) >= MAX_ITEMS:
                raise OverflowError("reminder.too_many")
            item = {"id": secrets.token_hex(5), "text": text, "at": float(at), "owner": clean_text(owner, 64),
                    "where": clean_text(where, 80), "rang": False}
            items[item["id"]] = item
            self._save()
            return dict(item)

    def cancel(self, which: str) -> int:
        wanted = clean_text(which, 80).lower()
        with self._lock:
            items = self._load()
            gone = [k for k, r in items.items() if wanted and (k == wanted or wanted in r["text"].lower())]
            for k in gone:
                del items[k]
            if gone:
                self._save()
            return len(gone)

    def upcoming(self, now: float | None = None, horizon: float = 7 * 86400) -> list[dict]:
        now = time.time() if now is None else now
        with self._lock:
            return sorted((dict(r) for r in self._load().values() if now - GRACE <= r["at"] <= now + horizon), key=lambda r: r["at"])

    def tick(self, now: float | None = None) -> tuple[list[dict], list[dict]]:
        now = time.time() if now is None else now
        with self._lock:
            items = self._load()
            rang, changed = [], False
            for k in [k for k, r in items.items() if now - r["at"] > GRACE]:
                del items[k]
                changed = True
            for r in items.values():
                if not r["rang"] and now >= r["at"]:
                    r["rang"], changed = True, True
                    rang.append(dict(r))
            if changed:
                self._save()
            shown = sorted((dict(r) for r in items.values() if r["at"] - now <= LEAD), key=lambda r: r["at"])
            return shown, rang


reminders = Reminders()

