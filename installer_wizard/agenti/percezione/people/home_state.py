"""Whether a person really came home, or was simply out of the camera's view.

Not being seen by a room camera says nothing about leaving the house. A person counts as
arriving only when there is evidence they had left:
- their phone, through the Home Assistant person linked to them, was away from home and came
  back after the last time the camera saw them, or is still away while they stand here;
- with no phone linked, the presence camera is set as the entrance camera
  (NUXIVA_CAMERA_ROLE=entrance), so not being seen there for a while means they went out.
"""
import os
import re
import unicodedata
from dataclasses import dataclass

ROLE_KEY = "NUXIVA_CAMERA_ROLE"
ENTRANCE = "entrance"
HOME = "home"
WORD = re.compile(r"[a-z0-9]+")


@dataclass
class Phone:
    entity: str
    home: bool
    since: float | None


def camera_role() -> str:
    try:
        from config import read_env
        value = read_env().get(ROLE_KEY) or os.environ.get(ROLE_KEY, "")
    except Exception:
        value = os.environ.get(ROLE_KEY, "")
    return ENTRANCE if str(value).strip().lower() == ENTRANCE else "room"


def _words(text: str) -> list[str]:
    plain = "".join(c for c in unicodedata.normalize("NFD", str(text or "").lower()) if unicodedata.category(c) != "Mn")
    return WORD.findall(plain)


def _stamp(value) -> float | None:
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return float(value)
    try:
        from datetime import datetime
        return datetime.fromisoformat(str(value)).timestamp()
    except ValueError:
        return None


def person_entity(name: str, entities: dict) -> str | None:
    """The Home Assistant person with the same full name, or the only one with the same first name."""
    wanted = _words(name)
    if not wanted:
        return None
    people = {eid: _words(e.get("name") or eid.split(".", 1)[1].replace("_", " "))
              for eid, e in entities.items() if eid.startswith("person.") and not e.get("disabled")}
    exact = [eid for eid, words in people.items() if words == wanted]
    if len(exact) == 1:
        return exact[0]
    first = [eid for eid, words in people.items() if words and words[0] == wanted[0]]
    return first[0] if len(first) == 1 else None


def phone(name: str) -> Phone | None:
    try:
        from agenti.home_assistant import home
        brain = home.brain
        entities, states = getattr(brain, "entities", None) or {}, getattr(brain, "states", None) or {}
    except Exception:
        return None
    eid = person_entity(name, entities)
    state = states.get(eid) if eid else None
    if not state or state.get("state") in (None, "", "unknown", "unavailable"):
        return None
    return Phone(eid, state.get("state") == HOME, _stamp(state.get("lc")))


def arrived(name: str, last_seen: float | None, role: str | None = None) -> tuple[bool, str]:
    """(came home?, why). last_seen is when the presence camera last saw this person."""
    found = phone(name)
    if found is not None:
        if not found.home:
            return True, "phone_away"
        if last_seen and found.since and found.since > last_seen:
            return True, "phone_returned"
        return False, "phone_home"
    if (role or camera_role()) == ENTRANCE and last_seen:
        return True, "entrance_camera"
    return False, "room_camera"
