"""«Riavvia il server» / «spegni il server» said to the assistant: only for who may administer it, and only after a yes."""
import re
import time

from agenti.authz import gate
from agenti.authz.principal import acting
from agenti.experts import admin

FACE = {"mode": "face"}
WAIT_S = 45.0
ASK = re.compile(
    r"^\W*(?:nuxiva\W+)?(?:per favore\W+|please\W+)?(?P<verb>riavvia(?:re)?|spegni|spegnere|reboot|restart|shut ?down|power ?off)\s+"
    r"(?:il\s+|the\s+)?server(?:\s+(?:di\s+)?nuxiva)?(?:\s+(?:ora|adesso|subito|now|per favore|please))*\W*$", re.I)
CANCEL = re.compile(r"^\W*(?:annulla|cancel)\s+(?:il\s+|lo\s+|the\s+)?(?:riavvio|spegnimento|reboot|shutdown)(?:\s+del\s+server)?\W*$", re.I)
YES = re.compile(r"^\W*(?:s[iì]|confermo|s[iì],?\s+confermo|procedi|yes|confirm)\W*$", re.I)
NO = re.compile(r"^\W*(?:no|annulla|cancel)\W*$", re.I)
DONE = {"reboot": "Riavvio il server tra un minuto. Per fermarlo dica «annulla il riavvio».",
        "poweroff": "Spengo il server tra un minuto. Per fermarlo dica «annulla lo spegnimento»."}
_pending: dict = {}


def _speaker() -> str:
    return acting().slug or ""


async def answer(text: str) -> tuple[str, dict]:
    """Raise LookupError when the sentence is not about the server's power."""
    asked = ASK.match(text)
    if asked:
        action = "reboot" if asked["verb"].lower().startswith(("ria", "reboot", "restart")) else "poweroff"
        decision = gate.tool("power_control", {"action": action})
        if not decision.allowed:
            return gate.refusal(decision), FACE
        _pending.update(action=action, who=_speaker(), until=time.time() + WAIT_S)
        word = "il riavvio" if action == "reboot" else "lo spegnimento"
        return f"Confermi {word} del server? Risponda «confermo» oppure «no».", FACE
    if CANCEL.match(text):
        _pending.clear()
        decision = gate.tool("power_control", {"action": "cancel"})
        if not decision.allowed:
            return gate.refusal(decision), FACE
        await admin.power("cancel")
        return "Ho annullato lo spegnimento programmato del server.", FACE
    if _pending and time.time() < _pending["until"] and _pending["who"] == _speaker():
        if YES.match(text):
            action = _pending["action"]
            _pending.clear()
            decision = gate.tool("power_control", {"action": action})
            if not decision.allowed:
                return gate.refusal(decision), FACE
            result = await admin.power(action, 1)
            if not result.startswith("codice di uscita 0"):
                return f"Non sono riuscito: {result[:200]}", FACE
            return DONE[action], FACE
        if NO.match(text):
            _pending.clear()
            return "Va bene, non faccio niente.", FACE
    raise LookupError("power")
