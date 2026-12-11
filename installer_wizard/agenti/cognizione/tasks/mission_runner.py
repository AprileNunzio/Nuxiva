import asyncio
import contextvars
import secrets

from agenti.tasks import commitments
from agenti.tasks import mission_engine as engine
from agenti.tasks import mission_plan

MAX_ACTIVE = 2
INSIDE = contextvars.ContextVar("nuxiva_mission_inside", default="")
ACTIVE: set[str] = set()
LOCKS: dict[str, asyncio.Lock] = {}
OUTPUT_LIMIT = 4000
ENDINGS = {
    "done": "Missione completata",
    "exhausted": "Missione fermata per budget esaurito",
    "escalated": "Missione in attesa di una tua decisione: il giudice ha respinto più tentativi",
    "cancelled": "Missione annullata",
}
REASONS = {"wall": "tempo", "runs": "esecuzioni", "steps": "passi", "tokens": "token", "judge": "giudice"}


class MissionBusy(Exception):
    pass


def _lock(mission_id: str) -> asyncio.Lock:
    return LOCKS.setdefault(mission_id, asyncio.Lock())


def _labels(ledger: dict) -> dict[str, str]:
    return {f"m{i}": m["title"] for i, m in enumerate(ledger["spec"]["milestones"])}


def summary(record: dict) -> str:
    ledger = record["ledger"]
    status = ledger["status"]
    total = len(ledger["spec"]["milestones"])
    head = ENDINGS.get(status, "Missione in corso")
    reason = REASONS.get(ledger.get("reason", ""), "")
    lines = [f"{head}{f' ({reason})' if reason and status != 'done' else ''}: {ledger['cursor']} tappe su {total}."]
    for entry in ledger["history"][-4:]:
        title = ledger["spec"]["milestones"][entry["milestone"]]["title"]
        mark = "superata" if entry["passed"] else "respinta"
        note = f". {entry['note']}" if entry["note"] else ""
        lines.append(f"- {title}: {mark} ({entry['score']}/100){note}")
    return "\n".join(lines)


async def _execute(goal: str, work: dict) -> tuple[str, list[dict]]:
    from agenti.agent.agent import agent
    steps: list[dict] = []
    output = await agent.run(mission_plan.brief(goal, work), steps, auto=f"Missione: {work['title'][:60]}")
    return str(output or ""), steps


async def _step(mission_id: str, record: dict, work: dict) -> dict:
    goal = record["ledger"]["spec"]["goal"]
    output, steps = await _execute(goal, work)
    judgement = await mission_plan.judge(work, output, steps)
    usage = {"runs": 1, "steps": len(steps), "tokens": mission_plan.tokens(mission_plan.brief(goal, work), output)}
    async with _lock(mission_id):
        fresh = engine.load(mission_id)
        if fresh["ledger"]["status"] != "running":
            return {"ledger": fresh["ledger"], "decision": {"action": "stop", "status": fresh["ledger"]["status"]}}
        fresh.setdefault("outputs", {})[str(work["milestone"])] = output[:OUTPUT_LIMIT]
        reply = await engine.call({"op": "record", "ledger": fresh["ledger"], "now_s": engine.now(), "usage": usage,
                                   "judgement": judgement})
        fresh["ledger"] = reply["ledger"]
        engine.save(mission_id, fresh)
        record.update(fresh)
    return reply


async def drive(mission_id: str, progress) -> dict:
    INSIDE.set(mission_id)
    ACTIVE.add(mission_id)
    try:
        record = engine.load(mission_id)
        reply = await engine.call({"op": "next", "ledger": record["ledger"], "now_s": engine.now()})
        while reply["decision"]["action"] == "work":
            async with _lock(mission_id):
                record = engine.load(mission_id)
                if record["ledger"]["status"] != "running":
                    break
                record["ledger"] = reply["ledger"]
                engine.save(mission_id, record)
            work = reply["decision"]
            progress(f"m{work['milestone']}", min(0.95, 0.05 + work["milestone"] / max(1, work["of"])))
            reply = await _step(mission_id, record, work)
        async with _lock(mission_id):
            record = engine.load(mission_id)
            if reply.get("ledger", {}).get("status") not in (None, "running") and record["ledger"]["status"] == "running":
                record["ledger"] = reply["ledger"]
                engine.save(mission_id, record)
        return {"summary": summary(record), "result": {"mission": mission_id, "status": record["ledger"]["status"]}}
    finally:
        ACTIVE.discard(mission_id)


def _launch(mission_id: str, record: dict) -> str:
    if len(ACTIVE) >= MAX_ACTIVE:
        raise MissionBusy("mission.busy")
    ACTIVE.add(mission_id)
    title = record["ledger"]["spec"]["goal"][:80]
    task_id = commitments.promise("mission", title, "tasks", lambda progress: drive(mission_id, progress),
                                  _labels(record["ledger"]), ref=mission_id, detail=record["ledger"]["spec"]["goal"])
    record["task"] = task_id
    engine.save(mission_id, record)
    return task_id


async def start(goal: str, hint: str, budget: dict, owner: str) -> tuple[str, dict]:
    if INSIDE.get():
        raise MissionBusy("mission.nested")
    milestones = await mission_plan.plan(goal, hint)
    spec = {"goal": goal, "milestones": milestones, "budget": budget}
    reply = await engine.call({"op": "open", "spec": spec, "now_s": engine.now()})
    mission_id = "m" + secrets.token_hex(5)
    record = {"id": mission_id, "owner": owner, "ledger": reply["ledger"], "outputs": {}}
    engine.save(mission_id, record)
    _launch(mission_id, record)
    return mission_id, record


def resume(mission_id: str) -> dict:
    record = engine.load(mission_id)
    if record["ledger"]["status"] != "running":
        raise engine.MissionRefused("mission.closed")
    if mission_id in ACTIVE:
        raise MissionBusy("mission.running")
    _launch(mission_id, record)
    return record


async def stop(mission_id: str, reason: str) -> dict:
    async with _lock(mission_id):
        record = engine.load(mission_id)
        reply = await engine.call({"op": "cancel", "ledger": record["ledger"], "reason": reason[:200]})
        record["ledger"] = reply["ledger"]
        engine.save(mission_id, record)
    return record
