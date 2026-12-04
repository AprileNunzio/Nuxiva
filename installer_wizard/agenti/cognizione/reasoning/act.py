import asyncio
import json
import time

from state import store

from agenti.reasoning import consent, episodes, mission, models, pipeline, state, traces
from agenti.reasoning.contracts import CHAT
from agenti.reasoning.invoker import Invoker

DONE = ("done", "replayed")


def active() -> bool:
    if not state.ready() or state.emergency_off():
        return False
    try:
        return json.loads(state.engine().status(state.now_ms()))["switch"]["mode"] == "active"
    except state.Unavailable:
        return False


def _reply(report: dict, invoker: Invoker, lang: str) -> str:
    done = [s for s in report["steps"] if s["status"] in DONE and s.get("output")]
    text = done[-1]["output"] if done else ""
    notes = [traces.message(key, lang) for key, hit in (("contradicted", any(s["status"] == "contradicted" for s in report["steps"])),
                                                         ("unverified", bool(report.get("unverified"))),
                                                         ("partial", not report["complete"])) if hit]
    return "\n".join([text, *notes]).strip()


def _actions(row: dict, awaiting: list[dict]) -> str:
    steps = {s["id"]: s.get("capability") or s["id"] for s in row["plan"].get("steps", [])}
    return ", ".join(sorted({steps.get(a["step"], a["step"]) for a in awaiting}))


async def _run(row: dict) -> tuple[dict, Invoker]:
    invoker = Invoker(row["text"], asyncio.get_running_loop())
    report = json.loads(await asyncio.to_thread(state.engine().execute, row["goal"], row["text"], row["role"], json.dumps(row["plan"]),
                                                state.journal_dir(), state.key(), invoker, consent.who(), state.now_ms()))
    return report, invoker


def _refusal(row: dict, breach: dict, started: float) -> dict:
    traces.add("mission_breach", row["public"], breach=breach["breach"], step=breach["step"])
    return {"reply": traces.message("mission_breach", row["lang"]), "ui": {"mode": "face"}, "intent": "reasoning",
            "agent": "reasoning · missione", "elapsed_ms": int((time.time() - started) * 1000), "plan": row["public"]}


def _answer(report: dict, invoker: Invoker, row: dict, started: float) -> dict | None:
    if report.get("awaiting"):
        consent.hold({**row, "consents": [a["consent"] for a in report["awaiting"]]})
        reply = traces.message("confirm", row["lang"]).format(actions=_actions(row, report["awaiting"]))
        return {"reply": reply, "ui": {"mode": "face"}, "intent": "reasoning", "agent": "reasoning · conferma",
                "elapsed_ms": int((time.time() - started) * 1000), "plan": row["public"]}
    if not any(s["status"] in DONE for s in report["steps"]):
        return None
    return {"reply": _reply(report, invoker, row["lang"]), "ui": invoker.ui, "intent": "reasoning",
            "agent": f"reasoning · {invoker.agent or 'plan'}", "elapsed_ms": int((time.time() - started) * 1000), "plan": row["public"]}


MAX_ROUNDS = 2


async def _replan(thought, text: str, role: str, lang: str, row: dict, report: dict, invoker: Invoker):
    tracker = None
    shape = episodes.shape_of(thought.goal)
    for _ in range(MAX_ROUNDS):
        statuses = [[s["step"], s["status"]] for s in report["steps"]]
        verdict = json.loads(state.engine().replan(json.dumps(row["plan"]), json.dumps(statuses), tracker))
        tracker = verdict["tracker"]
        if verdict["decision"] != "again":
            if verdict["decision"] != "nothing":
                traces.add("replan_stop", row["public"], decision=verdict["decision"], reason=verdict["reason"])
            break
        episodes.retried(report, row["plan"], shape)
        state.engine().forget(row["goal"], text)
        try:
            thought = await pipeline.think(text, role, exclude=verdict["exclude"])
        except (models.ModelFailed, state.Unavailable) as exc:
            store.event("WARN", f"Ripianificazione non riuscita: {exc}", "reasoning")
            break
        if not thought.executable or CHAT in thought.capabilities:
            break
        row = {"goal": thought.raw_goal, "text": text, "role": role, "lang": lang, "plan": thought.checked["plan"], "public": thought.public()}
        if mission.admit(row["plan"]) is not None:
            traces.add("replan_stop", row["public"], decision="stop", reason="mission_breach")
            break
        try:
            report, invoker = await _run(row)
        except (ValueError, OSError) as exc:
            store.event("ERROR", f"Esecuzione del piano ripianificato non riuscita: {exc}", "reasoning")
            break
        traces.add("replan", thought.public(), complete=report["complete"], exclude=verdict["exclude"])
    return row, report, invoker


async def attempt(text: str, role: str, lang: str) -> dict | None:
    started = time.time()
    try:
        thought = await pipeline.think(text, role)
    except (models.ModelFailed, state.Unavailable) as exc:
        store.event("WARN", f"Motore attivo non disponibile, uso il percorso precedente: {exc}", "reasoning")
        return None
    shape = episodes.shape_of(thought.goal)
    episodes.resolve(shape)
    if not thought.executable or CHAT in thought.capabilities:
        traces.add("fallback", thought.public())
        return None
    row = {"goal": thought.raw_goal, "text": text, "role": role, "lang": lang, "plan": thought.checked["plan"], "public": thought.public()}
    breach = mission.admit(row["plan"])
    if breach is not None:
        return _refusal(row, breach, started)
    try:
        report, invoker = await _run(row)
    except (ValueError, OSError) as exc:
        store.event("ERROR", f"Esecuzione del piano non riuscita, uso il percorso precedente: {exc}", "reasoning")
        traces.add("error", thought.public(), error=str(exc)[:200])
        return None
    row, report, invoker = await _replan(thought, text, role, lang, row, report, invoker)
    executed = any(s["status"] in DONE for s in report["steps"])
    unmet = mission.judge(row["plan"], report)
    if unmet is not None:
        traces.add("mission_unmet", row["public"], unmet=unmet["unmet"])
        report = {**report, "complete": False, "mission_unmet": True}
    episodes.begin(report, row["plan"], shape)
    traces.add("active", thought.public(), complete=report["complete"], executed=executed, errors=invoker.errors[:4],
               awaiting=len(report.get("awaiting", [])))
    return _answer(report, invoker, row, started)


async def answer_pending(text: str) -> dict | None:
    from agenti.agent.commands import NO, YES
    row = consent.waiting()
    if row is None:
        return None
    yes, no = bool(YES.search(text)), bool(NO.search(text))
    consent.take()
    if not (yes or no):
        consent.decide(row, False)
        return None
    started = time.time()
    failed = consent.decide(row, yes)
    if not yes:
        return {"reply": traces.message("cancelled", row["lang"]), "ui": {"mode": "face"}, "intent": "reasoning",
                "agent": "reasoning · conferma", "elapsed_ms": 0, "plan": row["public"]}
    if failed:
        store.event("WARN", f"Conferma non accettata: {', '.join(failed[:3])}", "reasoning")
        return {"reply": traces.message("consent_refused", row["lang"]), "ui": {"mode": "face"}, "intent": "reasoning",
                "agent": "reasoning · conferma", "elapsed_ms": 0, "plan": row["public"]}
    try:
        report, invoker = await _run(row)
    except (ValueError, OSError) as exc:
        store.event("ERROR", f"Ripresa del piano non riuscita: {exc}", "reasoning")
        return {"reply": traces.message("partial", row["lang"]), "ui": {"mode": "face"}, "intent": "reasoning",
                "agent": "reasoning · conferma", "elapsed_ms": 0, "plan": row["public"]}
    traces.add("resumed", row["public"], complete=report["complete"], errors=invoker.errors[:4])
    return _answer(report, invoker, row, started) or {"reply": traces.message("partial", row["lang"]), "ui": invoker.ui,
                                                       "intent": "reasoning", "agent": "reasoning · conferma",
                                                       "elapsed_ms": int((time.time() - started) * 1000), "plan": row["public"]}
