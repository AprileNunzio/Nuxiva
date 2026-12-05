import re

from config import env_get

from agenti.chat.shaping import measure

CJK = re.compile(r"[぀-ヿ㐀-鿿가-힯]")
DEFAULT_UNITS = 10
MIN_UNITS = 2
MAX_UNITS = 40


def enabled() -> bool:
    return env_get("NUXIVA_FAST_LANE", "1").strip().lower() not in {"0", "false", "off", "no"}


def limit() -> int:
    try:
        return min(MAX_UNITS, max(MIN_UNITS, int(float(env_get("NUXIVA_FAST_LANE_UNITS", str(DEFAULT_UNITS))))))
    except ValueError:
        return DEFAULT_UNITS


def units(text: str) -> float:
    cleaned = str(text or "")
    wide = len(CJK.findall(cleaned))
    return len(CJK.sub(" ", cleaned).split()) + wide / 2


QUESTION_MARKS = ("?", "？", "؟", ";", "՞", "፧")


def standalone_question(text: str) -> bool:
    cleaned = " ".join(str(text or "").split())
    if not cleaned or units(cleaned) > limit() or not cleaned.endswith(QUESTION_MARKS):
        return False
    return len(measure.sentences(cleaned)) <= 1


WORD = re.compile(r"\w{3,}", re.UNICODE)
SHARED_WORDS = 2


def words(text: str) -> set[str]:
    cleaned = str(text or "").casefold()
    found = set(WORD.findall(CJK.sub(" ", cleaned)))
    return found | {c for c in CJK.findall(cleaned)}


def follows_dialogue(text: str, earlier: list[str]) -> bool:
    asked = words(text)
    return any(len(asked & words(line)) >= SHARED_WORDS for line in earlier)
