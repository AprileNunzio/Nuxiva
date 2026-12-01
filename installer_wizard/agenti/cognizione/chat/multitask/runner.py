import asyncio
from dataclasses import dataclass

from state import store

from agenti.chat import streaming
from agenti.chat.dialogue import dialogue
from agenti.chat.multitask import awaiting


@dataclass(frozen=True)
class Session:
    device: str
    internal: bool
    who: str


def _outcome(task: dict, status: str, result: dict | None = None) -> dict:
    return {"id": task["id"], "text": task["text"], "kind": task["kind"], "after": list(task.get("after") or ()),
            "status": status, "result": result}


async def _one(task: dict, single, session: Session) -> dict:
    muted = streaming.sink.set(None)
    try:
        text = task["text"]
        if task.get("after") and not session.internal:
            text = dialogue.resolve(session.device, text)
        result = await single(text)
    except Exception as exc:
        store.event("ERROR", f"Compito «{task['text'][:80]}» non riuscito: {type(exc).__name__}: {exc}", "multitask")
        return _outcome(task, "failed")
    finally:
        streaming.sink.reset(muted)
    if not isinstance(result, dict):
        store.event("ERROR", f"Compito «{task['text'][:80]}» senza risultato valido", "multitask")
        return _outcome(task, "failed")
    if not session.internal and result.get("reply"):
        dialogue.remember(session.device, task["text"], result["reply"], result.get("intent", ""), session.who)
    return _outcome(task, "done", result)


async def _acts(ids: list[int], tasks: dict, single, session: Session, out: dict) -> None:
    for task_id in ids:
        if any(o["status"] == "awaiting" for o in out.values()):
            out[task_id] = _outcome(tasks[task_id], "deferred")
            continue
        before = awaiting.snapshot()
        outcome = await _one(tasks[task_id], single, session)
        if outcome["status"] == "done" and awaiting.raised(before):
            outcome["status"] = "awaiting"
        out[task_id] = outcome


async def _asks(ids: list[int], tasks: dict, single, session: Session, out: dict) -> None:
    for outcome in await asyncio.gather(*(_one(tasks[i], single, session) for i in ids)):
        out[outcome["id"]] = outcome


def _blocked(task: dict, out: dict) -> str | None:
    states = [out.get(d, {}).get("status") for d in task.get("after") or ()]
    if any(s in ("failed", "skipped", "held") for s in states):
        return "skipped"
    if any(s in ("awaiting", "deferred") for s in states):
        return "deferred"
    return None


async def execute(plan: dict, single, session: Session) -> list[dict]:
    tasks = {t["id"]: t for t in plan["tasks"]}
    out: dict[int, dict] = {}
    for wave in plan["waves"]:
        ready_asks, ready_acts = [], []
        for task_id in [*wave["parallel"], *wave["sequential"]]:
            stopped = _blocked(tasks[task_id], out)
            awaited = any(o["status"] == "awaiting" for o in out.values())
            if stopped is None and awaited and tasks[task_id]["kind"] == "act":
                stopped = "deferred"
            if stopped:
                out[task_id] = _outcome(tasks[task_id], stopped)
            elif task_id in wave["parallel"]:
                ready_asks.append(task_id)
            else:
                ready_acts.append(task_id)
        await asyncio.gather(_asks(ready_asks, tasks, single, session, out),
                             _acts(ready_acts, tasks, single, session, out))
    later = [o for o in out.values() if o["status"] == "deferred"]
    if later:
        held = {o["id"] for o in out.values() if o["status"] == "awaiting"}
        awaiting.defer([tasks[o["id"]] for o in sorted(later, key=lambda o: o["id"])], held)
    return [out[i] for i in sorted(out)]


async def resume(row: dict, single, session: Session) -> list[dict]:
    blocked = set(row["blocked"])
    tasks = sorted(row["tasks"], key=lambda t: t["id"])
    grew = True
    while grew:
        grew = False
        for task in tasks:
            if task["id"] not in blocked and task["kind"] == "act" and blocked.intersection(task.get("after") or ()):
                blocked.add(task["id"])
                grew = True
    held = [t for t in tasks if t["id"] in blocked]
    ready = [t for t in tasks if t["id"] not in blocked]
    ids = {t["id"] for t in ready}
    ready = [{**t, "after": [d for d in t.get("after") or () if d in ids]} for t in ready]
    done = await execute({"tasks": ready, "waves": _layers(ready)}, single, session)
    return sorted([*done, *(_outcome(t, "held") for t in held)], key=lambda o: o["id"])


def _layers(tasks: list[dict]) -> list[dict]:
    level: dict[int, int] = {}
    pending = list(tasks)
    while pending:
        placed = [t for t in pending if all(d in level for d in t["after"])]
        if not placed:
            raise ValueError("multitask.cycle")
        for task in placed:
            level[task["id"]] = 1 + max((level[d] for d in task["after"]), default=-1)
        pending = [t for t in pending if t["id"] not in level]
    waves = [{"parallel": [], "sequential": []} for _ in range(max(level.values(), default=-1) + 1)]
    for task in tasks:
        waves[level[task["id"]]]["parallel" if task["kind"] == "ask" else "sequential"].append(task["id"])
    return waves
