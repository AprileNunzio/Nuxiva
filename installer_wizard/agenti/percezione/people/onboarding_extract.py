from __future__ import annotations

import datetime
import re
from typing import Any

from agenti.people import learning

RELATION_WORDS = (
    "coniuge|moglie|marito|partner|compagn[oa]|fidanzat[oa]|sorella|fratello|"
    "madre|mamma|padre|pap[aà]|figli[oa]|genitore|nonn[oa]|nipote|zi[oa]|"
    "cugin[oa]|suocer[oa]|cognat[oa]|amic[oa]|collega|collaborat(?:ore|rice)|"
    "vicin[oa]|medic[oa]|dottor(?:e|essa)|sister|brother|wife|husband|mother|"
    "father|friend|colleague|hermana|hermano|amig[oa]|soeur|fr[eè]re|ami[e]?"
)

NAME_TOKEN = r"([A-ZÀ-Ýa-zà-ÿ][A-Za-zÀ-ÿ'’\-]{1,28})"

INTRO_PATTERNS = (
    re.compile(
        rf"\b(?:ti presento|vi presento|presento|conosci)\s+(?:(?:la\s+|il\s+|l['’])?(?:mi[oa]\s+)?(?P<rel>{RELATION_WORDS})\s+)?(?P<name>{NAME_TOKEN})\b",
        re.I,
    ),
    re.compile(
        rf"\b(?:lei|lui|quest[oa])\s+(?:[eè]|e')\s+(?:(?:la\s+|il\s+|l['’])?(?:mi[oa]\s+)?(?P<rel>{RELATION_WORDS})\s+)?(?P<name>{NAME_TOKEN})\b",
        re.I,
    ),
    re.compile(
        rf"\b(?:meet|this is|introduce you to)\s+(?:my\s+(?P<rel>{RELATION_WORDS})\s+)?(?P<name>{NAME_TOKEN})\b",
        re.I,
    ),
    re.compile(
        rf"\b(?:te presento a|je te pr[eé]sente)\s+(?:(?:mi|mon|ma)\s+(?P<rel>{RELATION_WORDS})\s+)?(?P<name>{NAME_TOKEN})\b",
        re.I,
    ),
)

STOP_NAMES = frozenset({
    "nuxiva", "oggi", "qui", "casa", "ciao", "salve", "buongiorno", "buonasera",
    "una", "uno", "persona", "ospite", "nuova", "nuovo", "the", "my", "this",
})

CONSENT_YES = re.compile(
    r"\b(?:s[iì]|certo|va bene|ok(?:ay)?|d'accordo|volentieri|procedi|acconsento|yes|sure|go ahead|claro|vale|oui|d'accord)\b",
    re.I,
)
CONSENT_NO = re.compile(
    r"\b(?:no\b|non voglio|preferisco di no|meglio di no|annulla|lascia stare|stop|cancel|no thanks|non merci)\b",
    re.I,
)
CHAT_OPT_OUT = re.compile(
    r"\b(?:non ho voglia|non mi va|un'altra volta|pi[uù] tardi|andiamo di fretta|ho fretta|basta domande|non ora|not now|maybe later|pas maintenant|ahora no)\b",
    re.I,
)
AGE_RX = re.compile(r"\b(?:ho|compio|faccio|i am|i'm|tengo|j'ai)\s+(\d{1,2})\s*(?:anni|years?|a[nñ]os|ans)\b", re.I)
BIRTHDAY_RX = re.compile(
    r"\b(?:nat[oa] il|compleanno (?:[eè]|e') il|born on)\s+(\d{1,2})\s+(gennaio|febbraio|marzo|aprile|maggio|giugno|luglio|agosto|settembre|ottobre|novembre|dicembre)\b",
    re.I,
)
LAST_NAME_RX = re.compile(
    r"\b(?:(?:di )?cognome(?:\s+(?:faccio|[eè]|e'))?|mi chiamo\s+[A-Za-zÀ-ÿ'’\-]+|my last name is|surname is)\s+([A-ZÀ-Ýa-zà-ÿ][A-Za-zÀ-ÿ'’\-]{1,32})\b",
    re.I,
)
SPELLING_LETTER_RX = re.compile(r"\b(?:con la|with(?:\s+a)?|con)\s+([a-z]{1,2})\b", re.I)
MUSIC_PLAY_RX = re.compile(r"\b(?:metti|mettimi|ascoltiamo|fai partire|play|put on)\b", re.I)
MONTHS_IT = {
    "gennaio": 1, "febbraio": 2, "marzo": 3, "aprile": 4, "maggio": 5, "giugno": 6,
    "luglio": 7, "agosto": 8, "settembre": 9, "ottobre": 10, "novembre": 11, "dicembre": 12,
}


def sanitize_name(raw: str) -> str:
    clean = " ".join(str(raw or "").replace("’", "'").split()).strip(" .,;:!?")
    clean = re.sub(r"[^A-Za-zÀ-ÿ' \-]", "", clean)[:32].strip()
    if len(clean) < 2 or clean.lower() in STOP_NAMES:
        return ""
    return clean[0].upper() + clean[1:]


def parse_introduction(text: str) -> dict[str, str] | None:
    flat = " ".join(str(text or "").split())
    if len(flat) < 6:
        return None
    for rx in INTRO_PATTERNS:
        m = rx.search(flat)
        if not m:
            continue
        name = sanitize_name(m.group("name") or "")
        if not name:
            continue
        rel = (m.group("rel") or "").strip().lower()
        return {"name": name, "relation": rel}
    return None


def classify_consent(text: str) -> bool | None:
    flat = " ".join(str(text or "").split())
    if not flat:
        return None
    if CONSENT_NO.search(flat):
        return False
    if CONSENT_YES.search(flat):
        return True
    return None


def wants_chat_opt_out(text: str) -> bool:
    return bool(CHAT_OPT_OUT.search(" ".join(str(text or "").split())))


def resolve_spelling_reply(text: str, candidates: list[str]) -> str | None:
    flat = " ".join(str(text or "").split())
    low = flat.lower()
    for cand in candidates:
        if cand.lower() in low:
            return cand
    m = SPELLING_LETTER_RX.search(flat)
    if m and candidates:
        letter = m.group(1).lower()
        for cand in candidates:
            if letter in cand.lower():
                other_match = [c for c in candidates if letter in c.lower()]
                if len(other_match) == 1:
                    return other_match[0]
    return None


def extract_onboarding_facts(text: str, active_topic: str = "") -> list[dict[str, Any]]:
    flat = " ".join(str(text or "").split())
    if len(flat) < 2:
        return []
    found: list[dict[str, Any]] = []
    for item in learning.extract_profile(flat):
        found.append({
            "field": item["field"],
            "kind": item["kind"],
            "value": item["value"],
            "slot": _field_to_slot(item["field"]),
            "evidence": item["evidence"],
        })
    mood = learning.detect_mood(flat)
    if mood:
        found.append({
            "field": "mood",
            "kind": "mood",
            "value": mood[0],
            "level": mood[1],
            "slot": "mood",
            "evidence": mood[2],
        })
    m_age = AGE_RX.search(flat)
    if m_age:
        age = int(m_age.group(1))
        if 3 <= age <= 115:
            year = datetime.date.today().year - age
            found.append({
                "field": "birthday",
                "kind": "text",
                "value": f"{year:04d}-01-01",
                "slot": "age_birthday",
                "evidence": flat[:140],
            })
    m_bday = BIRTHDAY_RX.search(flat)
    if m_bday:
        day = int(m_bday.group(1))
        month = MONTHS_IT.get(m_bday.group(2).lower(), 0)
        if 1 <= day <= 31 and 1 <= month <= 12:
            found.append({
                "field": "name_day",
                "kind": "text",
                "value": f"{day:02d}-{month:02d}",
                "slot": "age_birthday",
                "evidence": flat[:140],
            })
    m_last = LAST_NAME_RX.search(flat)
    if m_last:
        last = sanitize_name(m_last.group(1))
        if last:
            found.append({
                "field": "last_name",
                "kind": "text",
                "value": last,
                "slot": "last_name",
                "evidence": flat[:140],
            })
    elif active_topic == "last_name" and len(flat.split()) == 1:
        last = sanitize_name(flat)
        if last:
            found.append({
                "field": "last_name",
                "kind": "text",
                "value": last,
                "slot": "last_name",
                "evidence": flat[:140],
            })
    elif active_topic == "music_taste" and not any(f["field"] == "music" for f in found):
        val = learning._clean_value(flat)
        if val and not CONSENT_NO.search(flat):
            found.append({
                "field": "music",
                "kind": "tags",
                "value": val,
                "slot": "music_taste",
                "evidence": flat[:140],
            })
    elif active_topic == "food_taste" and not any(f["field"] in ("food_likes", "food_dislikes") for f in found):
        val = learning._clean_value(flat)
        if val and not CONSENT_NO.search(flat):
            found.append({
                "field": "food_likes",
                "kind": "tags",
                "value": val,
                "slot": "food_taste",
                "evidence": flat[:140],
            })
    return found


def wants_music_playback(text: str, active_topic: str) -> bool:
    flat = " ".join(str(text or "").split())
    if active_topic == "music_taste" and CONSENT_YES.search(flat):
        return True
    return bool(MUSIC_PLAY_RX.search(flat))


def _field_to_slot(field: str) -> str:
    if field in ("food_likes", "food_dislikes", "diet"):
        return "food_taste"
    if field == "music":
        return "music_taste"
    if field in ("hobbies", "drinks", "coffee", "books", "movies", "sports"):
        return "hobbies_drinks"
    if field in ("birthday", "name_day"):
        return "age_birthday"
    return field
