import re
import time
from contextlib import contextmanager

from state import store

from agenti.brain import stages, token_sink
from agenti.brain.llm import BrainUnavailable, generate
from agenti.chat import streaming
from agenti.chat.fastlane import gate, track
from agenti.chat.intents import detect_intent

AGENT = "fast_lane"
MAX_TOKENS = 320
LIVE_OR_SELF = re.compile(
    r"\b(widget\w*|scherm[oi]|display|strument[oi]|tool\w*|api|mcp|software|programm[ai]|pacchett[oi]"
    r"|server|debian|linux|serviz[io]|stato|process[io]|cpu|ram|memoria|disco|spazio|temperatura"
    r"|ip|rete|wi-?fi|docker|password|cassaforte|vault|segret[oi]|progett[oi]|timer|cronometr\w*"
    r"|sveglia|promemoria|agenda|calendario|email|mail|mappa|cartina|file|cartell\w*|telecamer\w*"
    r"|fotocamer\w*|luc[ie]|stanz[ae]|modello|3d|cad|che\s+or[ae]|ore\s+sono)\b", re.I)
COMPOUND_Q = re.compile(r"\be\s+(?:che|qual[ei]?|come|quanto|dove|chi|dimmi|mostrami)\b", re.I)
SYSTEM = (
    "Answer in {lang}. The question is standalone and general. Reply in one to three short spoken sentences of plain prose, "
    "without lists, markdown or symbols. If you are not sure, say so briefly. Never claim to have performed any action. "
    "Adapt vocabulary and depth to who is speaking when they state their age, job or level. "
    "If answering needs personal data, live data, the earlier conversation, a tool, an action, any exact calculation, "
    "or deep multi-step reasoning, "
    "reply with exactly {marker} and nothing else."
)
MARKER = "ESCALATE"


class _Held:
    def __init__(self) -> None:
        self.buffer = ""
        self.open = False
        self.escalated = False

    def push(self, text: str) -> None:
        if self.open:
            streaming.token(text)
            return
        self.buffer += text
        probe = self.buffer.lstrip().upper()
        if probe.startswith(MARKER):
            self.escalated = True
            return
        if len(probe) >= len(MARKER) or not MARKER.startswith(probe):
            self.open = True
            streaming.token(self.buffer)
            self.buffer = ""

    def flush(self) -> None:
        if not self.open and not self.escalated and self.buffer:
            streaming.token(self.buffer)
        self.buffer = ""


class _Sink:
    def token(self, text: str) -> None:
        streaming.token(text)

    def restart(self) -> None:
        return None


@contextmanager
def _streaming_into_chat():
    with token_sink.feeding(_Sink()):
        yield


def _earlier() -> list[str]:
    try:
        from agenti.chat import context
        from agenti.chat.dialogue import dialogue
        return [line for turn in dialogue.recent(context.device.get()) for line in (turn.text, turn.reply)]
    except (ImportError, AttributeError, OSError, ValueError):
        return []


def eligible(text: str, claims) -> bool:
    if not gate.enabled() or not track.worthwhile() or not gate.standalone_question(text):
        return False
    if LIVE_OR_SELF.search(text) or COMPOUND_Q.search(text):
        return False
    from agenti.actions import router as actions_router
    if actions_router.ACTIONISH.search(text) or actions_router.match(text):
        return False
    if gate.follows_dialogue(text, _earlier()):
        return False
    from agenti.chat import context, threads
    if threads.continues(context.device.get(), text):
        return False
    if detect_intent(text) != "conversation":
        return False
    return not claims.claiming(text)


async def answer(text: str, lang: str, started: float) -> dict | None:
    held = _Held()
    try:
        async with stages.stage("fast_lane", "Corsia rapida", "Domanda generale senza strumenti"):
            with _streaming_into_chat():
                reply = await generate(text, kind="chat", max_tokens=MAX_TOKENS, temperature=0.3,
                                       system=SYSTEM.format(lang=lang, marker=MARKER), on_token=held.push)
    except BrainUnavailable as exc:
        store.event("WARN", f"Corsia rapida non disponibile, uso il percorso completo: {exc}", "assistant")
        return None
    reply = str(reply or "").strip()
    escalated = held.escalated or reply.upper().startswith(MARKER)
    track.record(escalated)
    if escalated or not reply:
        return None
    held.flush()
    return {"reply": reply, "ui": {"mode": "face"}, "intent": "conversation", "agent": AGENT, "fast_lane": True,
            "elapsed_ms": int((time.monotonic() - started) * 1000)}
