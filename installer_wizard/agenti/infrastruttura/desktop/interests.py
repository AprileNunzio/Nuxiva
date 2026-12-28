import re

ANSA = "https://www.ansa.it/"
FEEDS = {
    "tecnologia": f"{ANSA}sito/notizie/tecnologia/tecnologia_rss.xml",
    "scienza": f"{ANSA}canale_scienza_tecnica/notizie/scienza_e_tecnica_rss.xml",
    "sport": f"{ANSA}sito/notizie/sport/sport_rss.xml",
    "economia": f"{ANSA}sito/notizie/economia/economia_rss.xml",
    "cultura": f"{ANSA}sito/notizie/cultura/cultura_rss.xml",
}
KEYWORDS = {
    "tecnologia": re.compile(r"tecnolog|tech|informatic|computer|programm|coding|gadget|robot|videogioc|gaming|intelligenza artificiale|\bia\b|\bai\b|smartphone|elettronic", re.I),
    "scienza": re.compile(r"scienz|astronom|spazio|fisica|biolog|chimic|ricerca|medicin", re.I),
    "economia": re.compile(r"econom|finanz|borsa|invest|cripto|bitcoin|trading|azioni|immobil", re.I),
    "cultura": re.compile(r"cultur|arte|teatro|cinema|fotograf|storia|letteratur|musei|mostre", re.I),
}
WHOLE_FIELD = {"sports": "sport", "books": "cultura", "movies": "cultura", "music": "cultura"}
SCANNED = ("hobbies", "custom_interests", "interests")
MAX_TOPICS = 3
MAX_TERM = 80


def _terms(profile: dict, key: str) -> list[str]:
    raw = profile.get(key)
    values = raw if isinstance(raw, list) else [raw] if raw else []
    return [str(v)[:MAX_TERM] for v in values if isinstance(v, (str, int)) and str(v).strip()]


def topics(profile: dict | None) -> list[str]:
    if not isinstance(profile, dict):
        return []
    found: dict[str, None] = {}
    for field, topic in WHOLE_FIELD.items():
        if _terms(profile, field):
            found[topic] = None
    for key in SCANNED:
        for term in _terms(profile, key):
            for topic, pattern in KEYWORDS.items():
                if pattern.search(term):
                    found[topic] = None
    return list(found)[:MAX_TOPICS]


def feeds(profile: dict | None) -> list[str]:
    return list(dict.fromkeys(FEEDS[t] for t in topics(profile)))
