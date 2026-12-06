import re

from config import env_get

from agenti.agent.agent import agent
from agenti.authz import gate

YES = re.compile(r"^\s*(s[iì]|certo|confermo|conferma|procedi|vai|ok|okay|va bene|fallo|esatto|s[iì] grazie)\b", re.I)
NO = re.compile(r"^\s*(no|annulla|lascia stare|ferma|stop|non farlo|aspetta)\b", re.I)
VERB = (r"(crea|creami|scrivi|scrivimi|salva|apri|aprimi|mostra|mostrami|invia|inviami|manda|mandami|spedisci|sposta"
        r"|copia|rinomina|cancella|elimina|avvia|esegui|lancia|imposta|metti|mettiti|togli|togliti|cambia|condividi"
        r"|comprimi|zippa|scarica|prepara|organizza|leggi|leggimi|elenca|trova|trovami|cerca|cercami|fai|fammi|chiudi"
        r"|archivia|modifica|correggi|aggiorna|riassumi|riassumimi|aggiungi)")
STRONG = re.compile(
    rf"\b{VERB}\w*\b.*\b(e-?mail|mail|posta elettronica|smb|condivis\w*|cartella di rete|allega\w*|zip)\b"
    rf"|\b{VERB}\w*\b[^.?!]*\b(e|poi|quindi|dopo)\s+{VERB}\w*"
    r"|\b(mettiti|togliti|indossa)\b.*\b(cappello|occhiali|cuffie)\b"
    r"|\b(ologramma|avatar)\b.*\b(fai|fa|metti|cambia|imposta|mostra|colore)\b"
    r"|\b(esegui|lancia)\b.*\b(comando|terminale|script)\b"
    r"|\bogni\s+(giorno|mattina|sera|notte|settimana|ora|\d+\s*(minut\w*|or[ae])|luned\w*|marted\w*|mercoled\w*"
    r"|gioved\w*|venerd\w*|sabato|domenica|weekend|fine settimana)\b"
    r"|\b(programmami|pianifica\w*|automatizza\w*)\b|\bprogramma\s+(un|una|ogni|di|che|per)\b"
    r"|\b(compiti|routine|attivit[àa]) programmat\w*"
    r"|\b(cancella|elimina|togli|ferma)\b.*\b(compito|routine|programmazione)\b", re.I)
APPROVE = re.compile(r"^\s*((?:ehi[, ]+)?(?:nuxiva|jarvis)[, ]+)?(approva|approvo|autorizz\w+|via libera)\b", re.I)
ALWAYS = re.compile(r"\b(sempre|d'ora in poi|ogni volta)\b", re.I)
REJECT = re.compile(r"^\s*((?:ehi[, ]+)?(?:nuxiva|jarvis)[, ]+)?(rifiuta|rifiuto|non approv\w+|nega)\b", re.I)
CREATE_WIDGET = re.compile(r"\b(?:crea|creami|aggiungi|genera|create|add|build)\b.{0,28}\bwidget\b", re.I)
CREATE_TOOL = re.compile(r"\b(?:crea|creami|aggiungi|forgia|create|add|forge)\b.{0,28}\b(?:strument[oi]|tool)\b", re.I)
CREATE_FEATURE = re.compile(r"\b(?:crea|creami|aggiungi|create|add)\b.{0,28}\b(?:funzionalit[àa]|feature)\b", re.I)
FORGE_GUARDS = (
    (CREATE_WIDGET, "create_widget"),
    (CREATE_TOOL, "create_tool"),
    (CREATE_FEATURE, "create_feature"),
)
WEAK = re.compile(
    rf"^\s*((?:ehi[, ]+)?(?:nuxiva|jarvis)[, ]+)?(per favore\s+)?{VERB}\w*\b.*\b(file|cartell\w*|directory|documento|progetto|widget|schermo"
    r"|strument\w*|tool\w*|funzionalit[àa]|modello|ologramma|avatar|comando|archivio|pagina|percorso|server|scambio|condivis\w*|pdf|docx|xlsx|pptx|excel"
    r"|word|foglio|timer|cronometr\w*|sveglia|promemoria|mappa|cartina|cad|freecad|openscad|kicad|software|pacchett\w*)\b", re.I)


def _forge_tool(text: str) -> str | None:
    for pattern, name in FORGE_GUARDS:
        if pattern.search(text):
            return name
    return None


def enabled() -> bool:
    return env_get("NUXIVA_AGENT", "1") != "0"


def _approvals() -> list:
    from agenti.autonomy import approvals
    return approvals.pending()


def strong(text: str) -> bool:
    if not enabled():
        return False
    if (APPROVE.search(text) or REJECT.search(text)) and _approvals():
        return True
    return agent.has_pending() or bool(STRONG.search(text)) or _forge_tool(text) is not None


def weak(text: str) -> bool:
    return enabled() and bool(WEAK.search(text))


async def answer(text: str) -> tuple[str, dict]:
    waiting = _approvals()
    if waiting and (APPROVE.search(text) or REJECT.search(text)):
        from agenti.autonomy.engine import autonomy
        item, yes = waiting[-1], bool(APPROVE.search(text))
        result = await autonomy.approve(item["id"], yes, bool(ALWAYS.search(text)))
        return f"{'Approvato' if yes else 'Rifiutato'}: {item['summary']}. {result}", {"mode": "face"}
    if agent.has_pending():
        if YES.search(text):
            return await agent.confirm(True), {"mode": "face"}
        if NO.search(text):
            return await agent.confirm(False), {"mode": "face"}
        agent.drop_pending()
    forge_name = _forge_tool(text)
    if forge_name is not None:
        decision = gate.tool(forge_name, {"text": text[:200]})
        if not decision.allowed:
            return gate.refusal(decision), {"mode": "face"}
        from agenti.chat import context as request_context
        request_context.specialist.set("forge")
    from agenti.agent import registry
    slot = registry.PRESENTED.set([])
    try:
        speech = await agent.run(text)
        return speech, registry.presented() or {"mode": "face"}
    finally:
        registry.PRESENTED.reset(slot)
