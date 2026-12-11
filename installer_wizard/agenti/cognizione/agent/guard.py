import json

FAILED = ("ERRORE", "NEGATO", "NON CARICATO", "NESSUNO")
STALL = 3
PASSIVE = "SCHEMA CARICATO"
EMPTY = "VUOTO: lo strumento non ha restituito nulla; verifica prima di proseguire e non inventare l'esito"


def failed(result: str) -> bool:
    return str(result).startswith(FAILED)


def _fingerprint(name: str, args: dict) -> str:
    return name + json.dumps(args, sort_keys=True, ensure_ascii=False, default=str)


def repeated(steps: list[dict], name: str, args: dict) -> str:
    mark = _fingerprint(name, args)
    same = [s for s in steps if _fingerprint(s["tool"], s["args"]) == mark and not str(s["result"]).startswith(PASSIVE)]
    if any(not failed(s["result"]) for s in same):
        return f"ERRORE: «{name}» è già stato eseguito con gli stessi argomenti: usa quel risultato invece di ripeterlo"
    if len(same) >= 2:
        return f"ERRORE: «{name}» è fallito due volte con gli stessi argomenti: cambia strategia o spiega il problema"
    return ""


def stalled(steps: list[dict]) -> bool:
    tail = steps[-STALL:]
    return len(tail) == STALL and all(failed(s["result"]) for s in tail)


def stop(steps: list[dict]) -> str:
    last = str(steps[-1]["result"]).split(":", 1)[-1].strip()[:200] if steps else ""
    return f"Mi fermo qui, signore: gli ultimi {STALL} tentativi non sono riusciti e non voglio tirare a indovinare. Ultimo problema: {last}"


def checked(result) -> str:
    text = "" if result is None else str(result)
    return text if text.strip() else EMPTY
