import math
import re

import native_core

K1 = 1.2
B = 0.75
NAME_BONUS = 8.0
MAX_QUERY = 512
MAX_RESULTS = 16
MAX_TEXT = 1500
SUFFIXES = ("zioni", "zione", "mente", "ando", "endo", "ing", "are", "ere", "ire", "es", "ed", "s", "i", "e", "a", "o")
WORD = re.compile(r"[^\W_]+")


def _root(word: str) -> str:
    for suffix in SUFFIXES:
        if word.endswith(suffix) and len(word) - len(suffix) >= 4:
            return word[: -len(suffix)]
    return word


def words(text: str) -> list[str]:
    return [_root(w.lower()) for w in WORD.findall(text) if len(w) > 1]


def _document(name: str, text: str) -> list[str]:
    return words(re.sub(r"[_.\-]", " ", name)) + words(text)


def _python_rank(query: str, entries: list[tuple[str, str]], limit: int) -> list[tuple[str, float]]:
    native_core.python_fallback("tools.rank")
    docs = [(name, _document(name, text)) for name, text in entries]
    frequency: dict[str, int] = {}
    for _, terms in docs:
        for term in set(terms):
            frequency[term] = frequency.get(term, 0) + 1
    n = len(docs) or 1
    average = max(sum(len(t) for _, t in docs) / n, 1.0)
    wanted = set(words(query))
    lowered = query.lower()
    hits = []
    for name, terms in docs:
        score = 0.0
        for term in wanted:
            tf = terms.count(term)
            if tf:
                idf = math.log((n - frequency[term] + 0.5) / (frequency[term] + 0.5) + 1.0)
                score += idf * tf * (K1 + 1) / (tf + K1 * (1 - B + B * len(terms) / average))
        if score > 0:
            hits.append((name, score + (NAME_BONUS if name in lowered else 0.0)))
    hits.sort(key=lambda h: (-h[1], h[0]))
    return hits[: min(limit, MAX_RESULTS)]


def rank(query: str, entries: list[tuple[str, str]], limit: int) -> list[str]:
    query = query[:MAX_QUERY]
    entries = [(name, text[:MAX_TEXT]) for name, text in entries]
    native = native_core.symbol("tools_rank")
    if native is not None:
        try:
            return [name for name, _ in native(query, entries, limit)]
        except (ValueError, TypeError, OverflowError):
            pass
    return [name for name, _ in _python_rank(query, entries, limit)]
