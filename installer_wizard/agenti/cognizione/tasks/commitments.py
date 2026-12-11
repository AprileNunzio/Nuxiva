import asyncio
import logging
from typing import Awaitable, Callable

from tasks import background

from agenti.tasks.registry import registry

log = logging.getLogger("nuxiva.tasks.commitments")
SHOW_TTL = 1800
NOTICE_TTL = 300
REASONS = {"interrupted": "si è interrotto per un riavvio", "cancelled": "è stato annullato"}


class Progress:
    def __init__(self, task_id: str, labels: dict[str, str]) -> None:
        self.task_id = task_id
        self.labels = labels

    def __call__(self, stage: str, progress: float) -> None:
        order = list(self.labels)
        index = order.index(stage) if stage in order else -1
        steps = [{"text": text, "state": "done" if i < index else "running" if i == index else "pending"}
                 for i, text in enumerate(self.labels.values())]
        registry.update(self.task_id, progress=progress, stage=self.labels.get(stage, stage), steps=steps)


Work = Callable[[Progress], Awaitable[dict]]


def _origin() -> tuple[str, str]:
    try:
        from agenti.chat import context
        return context.client.get(""), context.device.get("")
    except (ImportError, LookupError, AttributeError):
        return "", ""


def promise(kind: str, title: str, feature: str, work: Work, labels: dict[str, str], ref: str = "", detail: str = "") -> str:
    task_id = registry.start(kind, title, feature, ref, detail)
    client, device = _origin()
    from agenti.automations.steward import steward
    steward.watch(task_id, title, client, device)
    Progress(task_id, labels)(next(iter(labels), ""), 0.02)
    background(_run(task_id, work, labels))
    return task_id


async def _run(task_id: str, work: Work, labels: dict[str, str]) -> None:
    try:
        outcome = await work(Progress(task_id, labels))
    except asyncio.CancelledError:
        registry.fail(task_id, "cancelled")
        _finished(task_id)
        raise
    except Exception as exc:
        log.warning("Lavoro %s non riuscito: %s", task_id, type(exc).__name__)
        registry.fail(task_id, f"{type(exc).__name__}: {exc}")
        _finished(task_id)
        return
    if not registry.is_cancelled(task_id):
        registry.finish(task_id, str(outcome.get("summary") or ""), outcome.get("result") or {}, outcome.get("offer"))
    _finished(task_id)


def _finished(task_id: str) -> None:
    row = registry.get(task_id)
    if row is None:
        return
    from agenti.automations.bus import emit
    from agenti.automations.steward import steward
    emit("task_finished", {"task": task_id, "state": row["state"], "title": row["title"], "feature": row["feature"],
                           "watched": steward.watching(task_id)})


def _desk():
    from agenti.desktop.desk import desk
    return desk


def _remember(device: str, text: str) -> None:
    if not device:
        return
    try:
        from agenti.chat.dialogue import dialogue
        dialogue.remember(device, "", text, "task_delivery")
    except (ImportError, AttributeError, ValueError, TypeError) as exc:
        log.debug("Consegna non annotata nel dialogo: %s", exc)


def deliver(task_id: str, origin: dict | None = None, quiet: bool = False) -> str:
    row = registry.get(task_id)
    if row is None:
        raise LookupError(f"lavoro {task_id or '?'} sconosciuto")
    origin = origin or {}
    client = str(origin.get("client") or "") or None
    title = row["title"]
    voice = {} if quiet else {"announce": True}
    if row["state"] == "done":
        text = row["summary"] or f"«{title}» è pronto."
        result = row.get("result") or {}
        widget, data = result.get("widget"), result.get("data")
        if isinstance(widget, str) and isinstance(data, dict) and widget in _desk().widgets:
            key = str(result.get("key") or f"task:{task_id}")
            _desk().hide(key=key)
            _desk().show(widget, {**data, **voice, "speak": text}, key=key, ttl=SHOW_TTL, intent=True, client_id=client)
        else:
            _desk().show("notice", {"icon": "✅", "title": title, "text": text[:300], **voice, "speak": text},
                         key=f"task:{task_id}", ttl=NOTICE_TTL, client_id=client)
        _remember(str(origin.get("device") or ""), text)
        return f"consegnato: {title}"
    if row["state"] in ("error", "cancelled"):
        if row["state"] == "cancelled":
            return f"annullato: {title}"
        reason = REASONS.get(row["error"], row["error"] or "errore sconosciuto")
        text = f"Non sono riuscito a completare «{title}»: {reason}. Se vuole, lo riprovo."
        _desk().show("notice", {"icon": "⚠️", "title": title, "text": text[:300], "level": "warn", **voice, "speak": text},
                     key=f"task:{task_id}", ttl=NOTICE_TTL, client_id=client)
        _remember(str(origin.get("device") or ""), text)
        return f"fallito: {title} ({reason})"
    raise LookupError(f"«{title}» è ancora in corso")
