import re

from agenti.tasks.registry import registry

PROMISE = re.compile(
    r"[^.!?\n]*\b(?:"
    r"(?:te|ve|glie)\s*l[oaie]\s+(?:mostro|faccio\s+vedere|mando|invio|porto)\s+(?:appena|non\s+appena|quando|tra\s+poco)"
    r"|(?:ti|la|vi)\s+(?:avviso|avviser[oò]|faccio\s+sapere|aggiorno|richiamo)\s+(?:appena|non\s+appena|quando)"
    r"|appena\s+(?:è|sar[aà])\s+pront[oaie]"
    r"|(?:sto|stiamo)\s+(?:progettando|preparando|creando|generando|realizzando|lavorando)\b[^.!?\n]*\b(?:appena|quando)\s+(?:è|sar[aà])\s+pront"
    r"|i'?ll\s+(?:show|send|let)\s+(?:it\s+to\s+)?you\s+(?:know\s+)?(?:as\s+soon\s+as|when|once)"
    r")[^.!?\n]*[.!?]?",
    re.I,
)
HONEST = ("Non ho avviato nessun lavoro in background, quindi non posso promettere di mostrarlo più tardi: "
          "se vuole, lo chieda in modo esplicito (per esempio «crea una sfera in 3D») e lo avvio subito con l'avanzamento visibile.")


def started_since(since: float) -> bool:
    return any(r["created"] >= since for r in registry.rows())


def honest(result: dict, since: float) -> dict:
    reply = result.get("reply")
    if not isinstance(reply, str) or not PROMISE.search(reply) or started_since(since):
        return result
    kept = PROMISE.sub("", reply).strip()
    result["reply"] = f"{kept} {HONEST}".strip() if kept else HONEST
    result["promise_checked"] = "unbacked"
    return result
