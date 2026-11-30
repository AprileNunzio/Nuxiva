import logging
import time
from contextvars import ContextVar

from agenti.chat.shaping import learner
from agenti.chat.shaping.decide import Context

log = logging.getLogger("nuxiva.chat.shaping")
TEXT_PREFIXES = ("telegram:",)
current: ContextVar[Context] = ContextVar("nuxiva_reply_context", default=Context())


def channel_of(device: str) -> str:
    return "text" if str(device or "").startswith(TEXT_PREFIXES) else "voice"


def _alone(slug: str) -> bool | None:
    try:
        from agenti.people import identity
        if not slug:
            return None
        others = identity.strangers() > 0 or any(p.get("slug") != slug for p in identity.present())
        return not others
    except Exception as exc:
        log.info("Presenza non letta per la risposta: %s", type(exc).__name__)
        return None


def build(device: str, slug: str, followup: bool) -> Context:
    learner.note_turn(device, followup)
    interrupted, asked_more = learner.rates(device)
    now = time.localtime()
    return Context(channel=channel_of(device), hour=now.tm_hour + now.tm_min / 60.0, alone=_alone(slug),
                   interrupt_rate=interrupted, followup_rate=asked_more)


def activate(ctx: Context):
    return current.set(ctx)


def release(marker) -> None:
    current.reset(marker)
