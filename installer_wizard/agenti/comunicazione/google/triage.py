import re

from config import env_get

NOISE_LABELS = frozenset({"CATEGORY_PROMOTIONS", "CATEGORY_SOCIAL", "CATEGORY_FORUMS", "SPAM", "TRASH"})
IMPORTANT_LABELS = frozenset({"IMPORTANT", "STARRED"})
URGENT = re.compile(
    r"\b(?:urgent\w*|scadenz\w+|scade|sollecit\w+|fattur\w+|pagament\w+|bonifico|rimborso|contratt\w+|prenotazion\w+|"
    r"conferma\w*|riunione|colloquio|appuntamento|sicurezza|accesso|password|verifica|bolletta|multa|"
    r"urgent|deadline|invoice|payment|security|meeting|interview|reservation|action required)\b",
    re.I,
)
NOREPLY = re.compile(r"(?:no[-_.]?reply|do[-_.]?not[-_.]?reply|newsletter|mailer-daemon)", re.I)
MODES = ("all", "filtered", "important")
DEFAULT_MODE = "filtered"


def mode() -> str:
    value = env_get("NUXIVA_MAIL_TRIAGE", DEFAULT_MODE).strip().lower()
    return value if value in MODES else DEFAULT_MODE


def importance(mail: dict) -> str:
    labels = set(mail.get("labels") or [])
    if labels & IMPORTANT_LABELS:
        return "important"
    if labels & NOISE_LABELS or mail.get("bulk"):
        return "noise"
    subject = str(mail.get("subject") or "")
    if URGENT.search(subject):
        return "important"
    if NOREPLY.search(str(mail.get("address") or "")):
        return "noise"
    return "normal"


def wanted(mail: dict, chosen: str | None = None) -> bool:
    level = importance(mail)
    active = chosen or mode()
    if active == "all":
        return True
    if active == "important":
        return level == "important"
    return level != "noise"
