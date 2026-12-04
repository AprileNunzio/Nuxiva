import json
from collections.abc import Awaitable, Callable

from agenti.riunione import service

Speak = Callable[[dict, dict], Awaitable[dict | None]]
Notify = Callable[[str, str], None]

STEPS_PER_ROUND = 4


def _fallback(turn: dict, why: str) -> dict:
    who = turn["speaker"]
    if turn["reason"] == "owes_answer":
        return {"op": "post", "from": who, "kind": "answer", "reply_to": turn["reply_to"], "text": f"nessuna risposta: {why}"}
    if turn["reason"] == "chair_turn":
        return {"op": "close", "from": who, "text": f"riunione chiusa senza decisione: {why}", "force": True}
    return {"op": "post", "from": who, "kind": "position", "text": f"nessun contributo: {why}"}


def _pin(event: dict, turn: dict) -> dict:
    pinned = {**event, "from": turn["speaker"]}
    if event.get("op") == "post" and turn["reason"] == "owes_answer":
        pinned.update(kind="answer", reply_to=turn["reply_to"])
    return pinned


def _announce(notify: Notify | None, who: str, event: dict) -> None:
    if notify is not None and event.get("op") == "post":
        notify(who, f"{event.get('kind', '')}: {str(event.get('text', ''))[:140]}")


async def run(meeting_id: str, topic: str, chair: str, experts: dict[str, str], speak: Speak, *, rounds_max: int = 3,
              budget_tokens: int = 60_000, notify: Notify | None = None) -> dict:
    state = service.apply("", {"op": "open", "id": meeting_id, "topic": topic, "chair": chair,
                               "participants": [{"id": i, "role": r} for i, r in experts.items()],
                               "rounds_max": rounds_max, "budget_tokens": budget_tokens})
    problems: list[dict] = []
    for _ in range(rounds_max * (len(experts) + 2) * STEPS_PER_ROUND):
        meeting = json.loads(state)
        if meeting["status"] != "open":
            break
        turn = service.next_turns(state)[0]
        try:
            event = await speak(turn, meeting)
            if event is None:
                raise ValueError("meeting_empty_turn")
            event = _pin(event, turn)
            state = service.apply(state, event)
        except (ValueError, RuntimeError, OSError, TimeoutError) as exc:
            problems.append({"speaker": turn["speaker"], "reason": turn["reason"], "error": str(exc)[:160]})
            event = _fallback(turn, str(exc)[:80] or type(exc).__name__)
            state = service.apply(state, event)
        _announce(notify, turn["speaker"], event)
    final = json.loads(state)
    decision = next((m for m in reversed(final["messages"]) if m["kind"] == "decision"), None)
    return {"meeting": final, "decision": decision, "problems": problems, "complete": final["status"] == "closed"}
