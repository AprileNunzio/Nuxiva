import re

from config import env_get

from agenti.chat import pace

OPENERS = re.compile(
    r"^(?:qual[ei]?|quanto|quanta|quanti|quante|chi|cos'?\s?[èe]|che cos'?\s?[èe]|che cosa significa|cosa significa|"
    r"come si dice|in che anno|in quale|a che|quando|perch[eé]|come si chiama|what|who|when|why|how many|how much|"
    r"which|what's|who's)\b",
    re.I,
)
CONTEXTUAL = re.compile(
    r"\b(?:mi|mio|mia|miei|mie|me|io|noi|nostr\w+|ti|tuo|tua|tuoi|tue|te|tu|casa|salotto|cucina|camera|stanza|luce|luci|"
    r"mail|email|posta|calendario|agenda|impegni?|musica|canzone|brano|ricord\w+|appunt\w+|nota|note|ieri|oggi|domani|"
    r"stasera|stanotte|adesso|ora|meteo|tempo|ultim\w+|prossim\w+|questo|questa|quest[ei]|quello|quella|quell[ei]|lui|lei|"
    r"loro|anche|ancora|invece|allora|dimmi|fammi|accendi|spegni|apri|chiudi|imposta|crea|cerca|trova|mostra\w*|scrivi|"
    r"invia\w*|manda\w*|chiama|telefon\w+|my|mine|your|today|tomorrow|tonight|now|this|that|these|those|he|she|they|them|"
    r"turn|open|close|play|send|call|show|find|search|c'?[èe]|qui|qua|porta|citofono|telecamer\w+|webcam|fuori|dentro|"
    r"sveglia|timer|allarme)\b",
    re.I,
)
LEADING_LINK = re.compile(r"^\s*(?:e|ma|però|quindi|poi|and|but|so|then|also)\b", re.I)
MAX_WORDS = 10


def enabled() -> bool:
    return env_get("NUXIVA_FAST_LANE", "1").strip().lower() not in {"0", "false", "off", "no"}


def standalone_question(text: str) -> bool:
    cleaned = " ".join(str(text or "").split())
    if not cleaned or len(cleaned.split()) > MAX_WORDS:
        return False
    if not pace.simple(cleaned):
        return False
    if LEADING_LINK.match(cleaned) or CONTEXTUAL.search(cleaned):
        return False
    return bool(OPENERS.match(cleaned))
