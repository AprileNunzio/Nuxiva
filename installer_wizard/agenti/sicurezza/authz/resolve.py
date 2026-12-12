from config import env_get
from state import store

from agenti.authz.heard import heard
from agenti.authz.principal import ANONYMOUS, Principal, Strength

SESSION_DEVICES = ("admin", "remote")
TELEGRAM = "telegram:"
FACE_MIN_DEFAULT = 0.6


def face_min() -> float:
    try:
        return min(max(float(env_get("NUXIVA_AUTHZ_FACE_MIN", str(FACE_MIN_DEFAULT))), 0.3), 0.99)
    except ValueError:
        return FACE_MIN_DEFAULT


def voice_strong() -> float:
    from agenti.ear.voiceprint import margin, match_base
    return match_base() + margin()


def _profile(slug: str) -> dict | None:
    from agenti.people import people
    return people.load(slug) if slug else None


def _owner() -> dict | None:
    from agenti.people import people
    return next((p for p in people.all_profiles(light=True) if p.get("role") == "owner"), None)


def faces() -> list[dict]:
    people = store.presence.get("people", []) if isinstance(store.presence, dict) else []
    live = []
    for p in people:
        state = ((p.get("liveness") or {}).get("state") or "") if isinstance(p.get("liveness"), dict) else ""
        if p.get("known") and p.get("slug") and float(p.get("confidence") or 0.0) >= face_min() and state != "spoof":
            live.append({"slug": p["slug"], "live": state == "live"})
    return live


def strangers() -> int:
    people = store.presence.get("people", []) if isinstance(store.presence, dict) else []
    return sum(1 for p in people if not p.get("known"))


def _principal(profile: dict, strength: Strength, factors: tuple[str, ...], source: str = "") -> Principal:
    raw_zones = profile.get("allowed_zones") or ()
    zones_tuple = tuple(raw_zones) if isinstance(raw_zones, (list, tuple)) else ()
    return Principal(slug=profile["slug"], role=str(profile.get("role") or "guest"), strength=strength,
                     factors=factors, override=str(profile.get("authorization") or ""), source=source,
                     subrole=str(profile.get("subrole") or ""), zones=zones_tuple,
                     schedule=str(profile.get("allowed_schedule") or ""))


def for_session() -> Principal:
    owner = _owner()
    if not owner:
        return Principal(slug="", role="owner", strength=Strength.STRONG, factors=("session",))
    return _principal(owner, Strength.STRONG, ("session",))


def _telegram_chat(chat_id: str) -> dict | None:
    from agenti.telegram.bot import bot
    chat = bot.data.get("chats", {}).get(chat_id)
    return chat if isinstance(chat, dict) else None


def for_telegram(chat_id: str) -> Principal:
    chat = _telegram_chat(chat_id)
    if not chat:
        return ANONYMOUS
    person = str(chat.get("person") or "")
    profile = _profile(person) if person else (_owner() if chat.get("role") == "owner" else None)
    if not profile or not profile.get("slug"):
        return ANONYMOUS
    return _principal(profile, Strength.SINGLE, ("telegram",), "telegram")


def for_request(device: str, speaker: str, text: str) -> Principal:
    if device in SESSION_DEVICES:
        return for_session()
    if device.startswith(TELEGRAM):
        return for_telegram(device.removeprefix(TELEGRAM))
    if device == "remote_display":
        return ANONYMOUS
    seen = faces()
    proof = heard.verify(speaker, text, device="mic:local")
    if proof:
        profile = _profile(proof.slug)
        if not profile:
            return ANONYMOUS
        face = next((f for f in seen if f["slug"] == proof.slug), None)
        if len(seen) > 1 and face:
            active_slugs = [f["slug"] for f in seen if f.get("active_speaker") is True]
            if active_slugs and proof.slug not in active_slugs:
                return _principal(profile, Strength.WEAK, ("voice",), proof.device)
        if face and face["live"]:
            return _principal(profile, Strength.STRONG, ("voice", "face"), proof.device)
        if face or proof.score >= voice_strong():
            return _principal(profile, Strength.SINGLE, ("voice", "face") if face else ("voice",), proof.device)
        return _principal(profile, Strength.WEAK, ("voice",), proof.device)
    if len(seen) == 1 and strangers() == 0:
        profile = _profile(seen[0]["slug"])
        if profile:
            return _principal(profile, Strength.SINGLE if seen[0]["live"] else Strength.WEAK, ("face",), "camera:main")
    return ANONYMOUS
