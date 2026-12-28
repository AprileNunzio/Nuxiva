import json
import logging
import re
import threading
from pathlib import Path

from config import ETC_DIR, STATE_DIR
from cryptography.fernet import InvalidToken
from sealed import SealedFile

from agenti.sports.catalog import BY_CODE

log = logging.getLogger("nuxiva.sports")
HOUSEHOLD = "_casa"
MAX_TEAMS = 12
ALERTS = ("goals", "kickoff", "results", "f1")
_SLUG = re.compile(r"^[a-z0-9_][a-z0-9_-]{0,63}$")
_CODE = re.compile(r"^[A-Z]{3}$")
_COLOR = re.compile(r"^[0-9a-fA-F]{6}$")
_ID = re.compile(r"^\d{1,8}$")
_SPORT = re.compile(r"^[a-z][a-z0-9_]{1,23}$")
MAX_SPORTS = 16
LEGACY_ALIASES = {"household": HOUSEHOLD}


def blank() -> dict:
    return {"teams": [], "f1": False, "f1_drivers": [], "f1_teams": [], "alerts": {k: True for k in ALERTS},
            "proximity": True, "voice": True, "default_sport": "", "tv": {}, "picks": {}}


def _text(value, limit: int) -> str:
    return re.sub(r"[\x00-\x1f<>]", "", str(value or ""))[:limit]


def clean(raw: dict) -> dict:
    if not isinstance(raw, dict):
        raise ValueError("Preferenze non valide")
    out = blank()
    teams = []
    for t in (raw.get("teams") or [])[:MAX_TEAMS]:
        if not isinstance(t, dict) or t.get("league") not in BY_CODE or not _ID.match(str(t.get("id") or "")):
            raise ValueError("Squadra non valida")
        color = str(t.get("color") or "")
        teams.append({"league": t["league"], "id": str(t["id"]), "name": _text(t.get("name"), 60),
                      "abbr": _text(t.get("abbr"), 5), "color": color if _COLOR.match(color) else ""})
    out["teams"] = list({(t["league"], t["id"]): t for t in teams}.values())
    out["f1"] = bool(raw.get("f1"))
    out["f1_drivers"] = [d for d in dict.fromkeys(str(x).upper() for x in raw.get("f1_drivers") or []) if _CODE.match(d)][:6]
    out["f1_teams"] = [_text(x, 40) for x in dict.fromkeys(raw.get("f1_teams") or []) if str(x).strip()][:4]
    alerts = raw.get("alerts") if isinstance(raw.get("alerts"), dict) else {}
    out["alerts"] = {k: bool(alerts.get(k, True)) for k in ALERTS}
    out["proximity"] = bool(raw.get("proximity", True))
    out["voice"] = bool(raw.get("voice", True))
    default_sport = str(raw.get("default_sport") or "")
    out["default_sport"] = default_sport if _SPORT.match(default_sport) else ""
    tv = raw.get("tv") if isinstance(raw.get("tv"), dict) else {}
    out["tv"] = {k: _text(v, 60) for k, v in list(tv.items())[:MAX_SPORTS] if isinstance(k, str) and _SPORT.match(k) and _text(v, 60)}
    picks = raw.get("picks") if isinstance(raw.get("picks"), dict) else {}
    out["picks"] = {k: list(dict.fromkeys(n for n in (_text(x, 60) for x in v[:MAX_TEAMS]) if n))
                    for k, v in list(picks.items())[:MAX_SPORTS]
                    if isinstance(k, str) and _SPORT.match(k) and isinstance(v, list)}
    return out


class SportsPrefs:
    def __init__(self, path, key_path=None, legacy_path=None) -> None:
        self.path = Path(path)
        self._sealed = SealedFile(self.path, Path(key_path) if key_path else ETC_DIR / "sports.key")
        self._legacy = Path(legacy_path) if legacy_path else None
        self._lock = threading.RLock()
        self._data: dict | None = None

    @staticmethod
    def _sanitize(raw) -> dict:
        out: dict = {}
        for key, value in (raw if isinstance(raw, dict) else {}).items():
            slug = LEGACY_ALIASES.get(key, key)
            try:
                if isinstance(slug, str) and _SLUG.match(slug):
                    out[slug] = clean(value)
            except ValueError as exc:
                log.warning("Preferenze sportive di %s scartate: %s", slug, exc)
        return out

    def _quarantine(self, reason) -> None:
        target = self.path.with_suffix(".corrotto")
        log.error("Preferenze sportive illeggibili (%s): copia conservata in %s, riparto da zero", reason, target.name)
        self.path.replace(target)

    def _migrate(self) -> dict:
        if self._legacy is None or not self._legacy.exists():
            return {}
        try:
            data = self._sanitize(json.loads(self._legacy.read_text(encoding="utf-8")))
        except (OSError, ValueError) as exc:
            log.error("Preferenze sportive precedenti illeggibili, non migrate: %s", exc)
            return {}
        self._store(data)
        if self._sealed.load() == data:
            self._legacy.unlink(missing_ok=True)
            log.info("Preferenze sportive migrate in archivio cifrato (%d persone)", len(data))
        return data

    def _store(self, data: dict) -> None:
        self._sealed.save(data)

    def _all(self) -> dict:
        with self._lock:
            if self._data is None:
                if not self.path.exists():
                    self._data = self._migrate()
                else:
                    try:
                        self._data = self._sanitize(self._sealed.load())
                    except (InvalidToken, ValueError) as exc:
                        self._quarantine(exc)
                        self._data = {}
            return self._data

    def get(self, slug: str) -> dict:
        return dict(self._all().get(slug) or blank())

    def put(self, slug: str, raw: dict) -> dict:
        if not _SLUG.match(slug):
            raise ValueError("Persona non valida")
        value = clean(raw)
        with self._lock:
            data = dict(self._all())
            data[slug] = value
            self._store(data)
            self._data = data
        return value

    def forget(self, slug: str) -> bool:
        with self._lock:
            data = dict(self._all())
            if slug not in data:
                return False
            del data[slug]
            self._store(data)
            self._data = data
        return True

    def everyone(self) -> dict[str, dict]:
        return dict(self._all())

    def followed_teams(self) -> dict[tuple[str, str], dict]:
        out: dict[tuple[str, str], dict] = {}
        for slug, p in self._all().items():
            for t in p["teams"]:
                out.setdefault((t["league"], t["id"]), {**t, "fans": []})["fans"].append(slug)
        return out

    def f1_fans(self) -> list[str]:
        return [slug for slug, p in self._all().items() if p["f1"]]


prefs = SportsPrefs(STATE_DIR / "sports.sealed", ETC_DIR / "sports.key", STATE_DIR / "sports.json")
