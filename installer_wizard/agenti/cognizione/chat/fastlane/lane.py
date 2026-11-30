import time
from contextlib import contextmanager

from state import store

from agenti.brain import stages, token_sink
from agenti.brain.llm import BrainUnavailable, generate
from agenti.chat import streaming
from agenti.chat.fastlane import gate
from agenti.chat.intents import detect_intent

AGENT = "fast_lane"
MAX_TOKENS = 320
SYSTEM = (
    "Answer in {lang}. The question is standalone and general. Reply in one to three short spoken sentences of plain prose, "
    "without lists, markdown or symbols. If you are not sure, say so briefly. Never claim to have performed any action."
)


class _Sink:
    def token(self, text: str) -> None:
        streaming.token(text)

    def restart(self) -> None:
        return None


@contextmanager
def _streaming_into_chat():
    with token_sink.feeding(_Sink()):
        yield


def eligible(text: str, claims) -> bool:
    if not gate.enabled() or not gate.standalone_question(text):
        return False
    if detect_intent(text) != "conversation":
        return False
    return not claims.claiming(text)


async def answer(text: str, lang: str, started: float) -> dict | None:
    try:
        async with stages.stage("fast_lane", "Corsia rapida", "Domanda generale senza strumenti"):
            with _streaming_into_chat():
                reply = await generate(text, kind="chat", max_tokens=MAX_TOKENS, temperature=0.3, system=SYSTEM.format(lang=lang),
                                       on_token=streaming.token)
    except BrainUnavailable as exc:
        store.event("WARN", f"Corsia rapida non disponibile, uso il percorso completo: {exc}", "assistant")
        return None
    reply = str(reply or "").strip()
    if not reply:
        return None
    return {"reply": reply, "ui": {"mode": "face"}, "intent": "conversation", "agent": AGENT, "fast_lane": True,
            "elapsed_ms": int((time.monotonic() - started) * 1000)}
