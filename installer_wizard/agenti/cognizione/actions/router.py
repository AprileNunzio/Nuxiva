import re
from state import store

from agenti.actions.bluetooth import bluetooth_action
from agenti.actions.calc import calc_action, try_calc
from agenti.actions.common import log, note_gap
from agenti.actions.devices import device_action
from agenti.actions.diagnose import diagnose_action
from agenti.actions.files import file_action
from agenti.actions.packages import package_action
from agenti.actions.resources import resources_action
from agenti.actions.sites import site_action, sites_list_action
from agenti.actions.smb import smb_action
from agenti.actions.speed import speed_action
from agenti.actions.updates import updates_action

__all__ = ["CALC", "REFUSAL", "PROMISE", "promised", "ACTIONISH", "match", "handle", "calc_action", "try_calc", "diagnose_action", "note_gap"]
MAKE = (r"(?!\w*at[oaie]\b)(?:cre[aiou]\w*|fa(?:i|mmi|rmi|resti|rebbe|re)|fammi|gener\w*|costru\w*|realizz\w*"
        r"|progett\w*|svilupp\w*|prepar\w*|pubblic\w*)")
ROUTES = [
    (
        "bluetooth",
        re.compile(
            r"\b(collega|connetti|attacca|usa|scollega|disconnetti|stacca)\w*\b[^.?!]{0,30}"
            r"\b(cuffie|auricolari|cass[ae]|speaker|bluetooth|microfono bluetooth)\b",
            re.I,
        ),
        bluetooth_action,
    ),
    (
        "updates",
        re.compile(
            r"\b(aggiornament[oi]|update|upgrade|nuova versione|aggiorna(ti|rti|re)?\s+(il\s+)?(sistema|nuxiva|tutto|pacchetti|software)"
            r"|(installa|applica)\s+(gli\s+)?aggiornamenti|sei aggiornato)\b",
            re.I,
        ),
        updates_action,
    ),
    (
        "speedtest",
        re.compile(
            r"\b(velocit[àa]\s+(della\s+|di\s+)?(connessione|internet|rete|linea|banda|fibra|adsl)"
            r"|speed\s?test|(?:quanto|com'?[èe]|quant'?[èe])\s+(?:(?:va|corre|[èe])\s+)?(?:veloce\s+)?(?:internet|la connessione|la rete|la linea|la fibra|il wi-?fi)(?:\s+veloce)?(?=\s*\?|\s*$|\s+(?:oggi|adesso|ora))"
            r"|test (della |di )?(velocit[àa]|banda|connessione)|banda (disponibile|internet))\b",
            re.I,
        ),
        speed_action,
    ),
    (
        "smb",
        re.compile(
            r"\b(smb|samba|cifs)\b|\b(cartella|directory|share|risorsa)\b[^.?!]{0,40}\bcondivis\w*"
            r"|\bcondivis\w*[^.?!]{0,30}\b(cartella|directory)\b",
            re.I,
        ),
        smb_action,
    ),
    (
        "sites_list",
        re.compile(r"\b(quali|elenca\w*|dove\s+(sono|trovo|vedo|posso\s+vedere)|mostra\w*|lista)\b[^.?!]{0,25}"
                   r"\b(siti|sito\s+che\s+hai|miei\s+siti|tuoi\s+siti)\b", re.I),
        sites_list_action,
    ),
    (
        "site",
        re.compile(
            r"\b" + MAKE + r"\b[^.?!]{0,40}"
            r"\b(sito|pagina web|landing page|homepage|portfolio online)\b",
            re.I,
        ),
        site_action,
    ),
    (
        "file",
        re.compile(
            r"\b(?:" + MAKE + r"|scriv\w*|salva\w*)\b[^.?!]{0,25}\b(un |il |nuovo )?"
            r"(file|documento di testo|file di testo|txt)\b",
            re.I,
        ),
        file_action,
    ),
    (
        "device",
        re.compile(
            r"\b(ip|indirizzo)\b[^.?!]{0,40}\b(del|di|della|dello)\b|\b(cerca|trova|trovami)\b[^.?!]{0,40}"
            r"\b(dispositiv\w*|telefono|smartphone|pc|computer|tv|stampante|device)\b[^.?!]{0,40}"
            r"\b(rete|chiamat\w*|di nome)\b|\b(cerca|trova)\b[^.?!]{0,60}\b(in|nella|sulla) rete\b",
            re.I,
        ),
        device_action,
    ),
    (
        "resources",
        re.compile(
            r"\b(ram|memoria (ram|usata|libera|occupata|disponibile)|spazio (su|sul|del|nel|libero)\s*(disco)?"
            r"|disco (pieno|libero|occupato)|quanto (disco|spazio)|uso (della |del )?(cpu|processore|memoria)"
            r"|carico (del )?(sistema|processore|cpu)|temperatura (della |del )?(cpu|processore|server))\b",
            re.I,
        ),
        resources_action,
    ),
    (
        "package",
        re.compile(
            r"\binstalla(mi)?\s+(il\s+|lo\s+|l'|un\s+)?(programma\s+|pacchetto\s+|software\s+)?(?!gli\b|tutti\b|aggiorn)[a-z0-9][a-z0-9.+\-]{1,40}\b",
            re.I,
        ),
        package_action,
    ),
]


CALC = re.compile(
    r"\d.*\b(calcol\w*|quanto (fa|fanno|vale|valgono|avr[òo]|ottengo|costa|pago|risparmio)|radice|logaritm\w*"
    r"|interess[ei]|rata|mutuo|percentual\w*|media|somma|prodotto|potenza|elevat\w*|moltiplic\w*|divis\w*"
    r"|arrotond\w*|decimal\w*|fattoriale|seno|coseno|tangente|equazion\w*|converti\w*)\b"
    r"|\b(calcol\w*|quanto (fa|vale|avr[òo]))\b.*\d",
    re.I | re.S,
)


REFUSAL = re.compile(
    r"\b(non (ho|possiedo) (la )?(capacit[àa]|accesso|possibilit[àa])|non (posso|riesco a|sono in grado|capisco|comprendo|ho capito|mi [èe] chiar[oa])"
    r"|come (assistente|intelligenza artificiale|ia|ai)\b|non ho (modo|strumenti)|non mi [èe] possibile"
    r"|non dispongo\b|non ho (accesso|dati|informazioni|notizie)\b|non sono a conoscenza|dati in tempo reale|informazioni aggiornate"
    r"|richiesta (non chiara|ambigua|incomprensibile)|errore di trascrizione)",
    re.I,
)
PROMISE = re.compile(
    r"^\W*(?:subito|certamente|certo|ricevuto|ok|va bene|perfetto)?\W*(?:signore\W+)?(?:procedo|mi metto|inizio|avvio|"
    r"lo faccio|ci penso io|sto (?:scaricando|controllando|cercando|procedendo))\b", re.I)


ACK_ONLY = re.compile(r"^\W*(?:subito|certamente|certo|ricevuto|ok|va bene|perfetto|d'accordo|right away|sure|of course)"
                      r"\W*(?:signore|sir)?\W*$", re.I)


def promised(reply: str) -> bool:
    text = (reply or "").strip()
    return len(text) < 220 and bool(PROMISE.search(text) or ACK_ONLY.match(text)
                                    or re.search(r"\bsubito,? signore\W+procedo\b", text, re.I))


ACTIONISH = re.compile(
    r"\b(controlla|verifica|dimmi|mostrami|elenca|trova|cerca|quant[aieo]|qual[ei]?|che|come)\b.*"
    r"\b(rete|ip|porte?|servizi|processi|dispositiv\w*|wi-?fi|kernel|versione|uptime|acceso|dns|ping"
    r"|log|docker|container|usb|dischi?|partizion\w*|cpu|processore|scheda|gpu|sistema operativo"
    r"|debian|modell[oi]|ollama|router|gateway|interfacc\w*|mac address|hostname|utenti)\b",
    re.I,
)


COMPLEX_SITE = re.compile(
    r"\b(php|javascript|js|typescript|node|react|vue|laravel|symfony|mysql|database|sql|login|accesso|registrazion\w*"
    r"|autenticazion\w*|carrello|acquist\w*|e-?commerce|checkout|pagament\w*|backend|api|md3|material|dashboard"
    r"|admin|pagine|separat\w+|multi-?pagina|sicurezza|modern\w*)\b",
    re.I,
)


def match(text: str) -> tuple[str, object] | None:
    if re.search(r"\b(google|drive|keep|gmail|calendario|agenda)\b", text, re.I):
        return None
    for name, pattern, fn in ROUTES:
        if name == "site" and COMPLEX_SITE.search(text):
            continue
        if pattern.search(text):
            return name, fn
    return None


ACTION_TOOLS = {
    "package": "packages",
    "updates": "packages",
    "smb": "share_folder",
    "file": "write_file",
    "site": "create_site",
    "bluetooth": "run_command",
    "device": "debian_status",
    "resources": "debian_status",
    "sites_list": "list_dir",
    "speedtest": "http_get",
}


async def handle(text: str) -> tuple[str, dict, str] | None:
    found = match(text)
    if not found:
        return None
    name, fn = found
    tool_name = ACTION_TOOLS.get(name)
    if tool_name:
        from agenti.authz import gate
        decision = gate.tool(tool_name, {"action": name})
        if not decision.allowed:
            return gate.refusal(decision), {"mode": "face"}, f"autorizzazioni · {name}"
    try:
        speech, ui = await fn(text)
    except LookupError:
        return None
    except Exception as exc:
        log.exception("Azione %s non riuscita", name)
        store.event("WARN", f"Azione {name} non riuscita: {exc}", "actions")
        note_gap(text, f"{name}: {exc}")
        return f"Ho provato, ma l'operazione non è riuscita: {str(exc)[:200]}", {"mode": "face"}, f"azione · {name}"
    return speech, ui, f"azione · {name}"
