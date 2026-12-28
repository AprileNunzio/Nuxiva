import json
import re
import unicodedata
from functools import lru_cache
from pathlib import Path

DATA = Path(__file__).with_name("phantoms.json")
MIN_LETTERS = 2
MIN_UNIQUE_RATIO = 0.34
REPETITION_MIN_TOKENS = 4


def normalize(text: str) -> str:
    decomposed = unicodedata.normalize("NFKD", text)
    stripped = "".join(c for c in decomposed if not unicodedata.combining(c))
    return " ".join(re.sub(r"[^\w\s]", " ", stripped.casefold().replace("'", " ")).split())


@lru_cache(maxsize=1)
def _catalog() -> tuple[tuple[str, ...], frozenset[str]]:
    data = json.loads(DATA.read_text(encoding="utf-8"))
    phrases = tuple(normalize(p) for p in data.get("phrases", []))
    exact = frozenset(normalize(p) for p in data.get("exact", []))
    return phrases, exact


def is_phantom(text: str) -> bool:
    folded = normalize(text)
    if sum(c.isalpha() for c in folded) < MIN_LETTERS:
        return True
    phrases, exact = _catalog()
    if folded in exact:
        return True
    if any(phrase in folded for phrase in phrases):
        return True
    tokens = folded.split()
    return len(tokens) >= REPETITION_MIN_TOKENS and len(set(tokens)) / len(tokens) < MIN_UNIQUE_RATIO
