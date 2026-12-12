import asyncio
import re
import time

from state import store

from agenti.chat.multitask import awaiting, compose, decompose, engine, runner
from agenti.chat.multitask.runner import Session

QUESTION_MARKS = ("?", "？", "؟", ";")
COMPOUND_CLAUSE = re.compile(
    r"\b(?:e|ed|poi|inoltre|anche|and|then|also|et|puis|y|luego)\s+"
    r"(?:che|cosa|quale|quali|quanto|quanti|come|dove|quando|chi|dimmi|apri|imposta|mostra|crea|"
    r"what|which|how|where|when|who|tell|open|set|show|create|"
    r"quel|quelle|comment|o[uù]|quand|que|cu[aá]l|c[oó]mo|d[oó]nde|cu[aá]ndo)\b",
    re.I,
)


async def _learn(text: str, lang: str, gaps: list[str] | None) -> None:
    try:
        await asyncio.to_thread(engine.learn, text, lang, gaps)
    except (OSError, ValueError) as exc:
        store.event("WARN", f"Apprendimento dei separatori non salvato: {exc}", "multitask")


async def plan_for(text: str, lang: str) -> dict | None:
    if not engine.enabled():
        return None
    from agenti.agency import commands as agency_commands
    if agency_commands.recognizes(text):
        return None
    try:
        seen = await asyncio.to_thread(engine.assess, text, lang)
    except (OSError, ValueError) as exc:
        store.event("WARN", f"Valutazione dei comandi multipli non riuscita: {exc}", "multitask")
        return None
    if not seen["probe"] and not COMPOUND_CLAUSE.search(text):
        return None
    hit, plan = decompose.cached(text, lang)
    if hit:
        return plan
    if _warmup_only(seen) and _plain_question(text) and not COMPOUND_CLAUSE.search(text):
        from tasks import background
        background(_study(text, lang))
        return None
    return await _decide(text, lang, seen)


def _warmup_only(seen: dict) -> bool:
    return list(seen.get("reasons") or []) == ["warmup"] and not seen.get("enumerated")


def _plain_question(text: str) -> bool:
    from agenti.chat.fastlane import gate
    from agenti.chat.intents import detect_intent
    asked = str(text or "").rstrip().endswith(QUESTION_MARKS)
    return asked and gate.standalone_question(text) and detect_intent(text) == "conversation"


async def _study(text: str, lang: str) -> None:
    if decompose.available():
        await _decide(text, lang, {"enumerated": False})


async def _decide(text: str, lang: str, seen: dict) -> dict | None:
    proposal = await decompose.propose(text) if decompose.available() else None
    if proposal is None:
        return _structural(text) if seen["enumerated"] else None
    try:
        plan = engine.validate(text, proposal)
    except ValueError as exc:
        store.event("INFO", f"Scomposizione scartata dalla verifica: {exc}", "multitask")
        decompose.remember(text, lang, None)
        return None
    await _learn(text, lang, plan["gaps"] if plan["multi"] else None)
    chosen = plan if plan["multi"] else None
    decompose.remember(text, lang, chosen)
    return chosen


def _structural(text: str) -> dict | None:
    try:
        plan = engine.enumerated(text)
    except ValueError as exc:
        store.event("INFO", f"Elenco di comandi non separabile: {exc}", "multitask")
        return None
    return plan if plan["multi"] else None


def _merged(outcomes: list[dict], lang: str, voice: bool, started: float, lead: dict | None = None) -> dict:
    rows = ([{"id": -1, "text": "", "kind": "act", "status": "done", "result": lead}] if lead else []) + outcomes
    return {"reply": compose.reply(rows, lang, voice), "ui": compose.ui(rows), "intent": "multitask",
            "agent": f"multitasking · {len(outcomes)}", "tasks": compose.public(outcomes),
            "elapsed_ms": int((time.monotonic() - started) * 1000)}


def _single(core_call, speech_lang: dict, slug: str):
    from agenti.chat import assistant, brain_engine

    async def single(query: str) -> dict:
        return await brain_engine.answer(query, slug) or await assistant.handle(query, core_call, speech_lang)
    return single


async def answer(text: str, core_call, speech_lang: dict, slug: str, device: str, internal: bool, who: str = "") -> dict:
    from agenti.chat import context
    started, lang, voice = time.monotonic(), speech_lang.get("lang", "it"), bool(context.voice.get())
    single = _single(core_call, speech_lang, slug)
    session = Session(device=device, internal=internal, who=who)
    holding = awaiting.waiting() and awaiting.holding()
    plan = await plan_for(text, lang)
    if plan is None:
        result = await single(text)
        if not holding or awaiting.holding() or not _settled(text):
            return result
        row = awaiting.take()
        if row is None:
            return result
        outcomes = await runner.resume(row, single, session)
        return _merged(outcomes, lang, voice, started, result)
    token = context.whole.set(text)
    try:
        outcomes = await runner.execute(plan, single, session)
    finally:
        context.whole.reset(token)
    merged = _merged(outcomes, lang, voice, started)
    if not internal:
        merged["dialogue_recorded"] = True
    return merged


def _settled(text: str) -> bool:
    from agenti.agent.commands import NO, YES
    return bool(YES.search(text) or NO.search(text))
