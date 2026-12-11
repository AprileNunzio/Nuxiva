import re

from agenti.agent.registry import tool
from agenti.authz.principal import current
from agenti.tasks import mission_engine as engine
from agenti.tasks import mission_runner as runner

SLUG = re.compile(r"^[a-z0-9_-]{1,64}$")
FAILURES = {
    "mission.binary_missing": "Il motore delle missioni non è installato: va eseguito il passo di installazione dei componenti nativi.",
    "mission.busy": f"Ci sono già {runner.MAX_ACTIVE} missioni in corso: aspetta che una finisca o fermane una.",
    "mission.nested": "Una missione non può avviarne un'altra.",
    "mission.running": "La missione è già in corso.",
    "mission.closed": "La missione è già conclusa e non si può riprendere.",
    "mission.unknown": "Non trovo questa missione.",
}


def _owner() -> str:
    slug = (current.get().slug or "ospite").lower()
    return slug if SLUG.match(slug) else "ospite"


def _failure(exc: Exception) -> str:
    code = str(exc)
    return FAILURES.get(code, f"Operazione non riuscita ({code}).")


def _number(value, low: float, high: float, fallback: float) -> float:
    try:
        number = float(value)
    except (TypeError, ValueError):
        return fallback
    return max(low, min(high, number)) if number > 0 else fallback


def _budget(hours, runs) -> dict:
    wall = int(_number(hours, 0.02, 720, 6) * 3600)
    count = int(_number(runs, 1, 500, 24))
    return {"runs": count, "steps": min(20000, count * 40), "tokens": min(50_000_000, count * 60_000), "wall_s": max(60, wall)}


def _mine(mission_id: str) -> dict:
    record = engine.load(str(mission_id or "").strip())
    if record.get("owner") != _owner():
        raise engine.MissionRefused("mission.unknown")
    return record


def _line(record: dict) -> str:
    ledger = record["ledger"]
    return f"{record['id']} · {ledger['status']} · {ledger['cursor']}/{len(ledger['spec']['milestones'])} · {ledger['spec']['goal'][:80]}"


@tool("mission_start",
      "Avvia una missione lunga e autonoma: la divide in tappe con criteri, la esegue con un budget di tempo ed esecuzioni e fa giudicare ogni tappa prima di proseguire",
      {"goal": "obiettivo completo della missione", "hints": "indicazioni facoltative sulle tappe", "hours": "ore massime, predefinito 6",
       "runs": "esecuzioni massime, predefinito 24"},
      agent="agent", effects=("write",))
async def mission_start(goal: str, hints: str = "", hours: str = "", runs: str = "") -> str:
    text = " ".join(str(goal or "").split())
    if len(text) < 8:
        return "Descrivi l'obiettivo della missione in modo completo."
    try:
        mission_id, record = await runner.start(text[:4000], str(hints or "")[:1000], _budget(hours, runs), _owner())
    except (engine.MissionUnavailable, engine.MissionRefused, runner.MissionBusy) as exc:
        return _failure(exc)
    stages = "\n".join(f"{i + 1}. {m['title']}" for i, m in enumerate(record["ledger"]["spec"]["milestones"]))
    budget = record["ledger"]["spec"]["budget"]
    return (f"Missione {mission_id} avviata con {budget['runs']} esecuzioni e {budget['wall_s'] // 3600 or 1} ore al massimo. "
            f"Tappe:\n{stages}\nTi avviso a ogni conclusione; ogni pubblicazione o spesa resta in attesa della tua approvazione.")


@tool("mission_status", "Mostra lo stato delle missioni lunghe: tappe superate, voti del giudice e budget usato",
      {"mission": "codice della missione, vuoto per l'elenco"}, agent="agent", effects=("read",))
async def mission_status(mission: str = "") -> str:
    if not str(mission or "").strip():
        rows = [r for r in engine.listing() if r.get("owner") == _owner()][:10]
        return "\n".join(_line(r) for r in rows) or "Nessuna missione."
    try:
        record = _mine(mission)
    except engine.MissionRefused as exc:
        return _failure(exc)
    spent = record["ledger"]["spent"]
    return runner.summary(record) + f"\nUsati: {spent['runs']} esecuzioni, {spent['steps']} passi, circa {spent['tokens']} token."


@tool("mission_control", "Ferma o riprende una missione lunga",
      {"mission": "codice della missione", "action": "stop oppure resume", "reason": "motivo facoltativo"},
      agent="agent", effects=("write",))
async def mission_control(mission: str, action: str, reason: str = "") -> str:
    try:
        record = _mine(mission)
        if str(action or "").strip().lower() in ("resume", "riprendi"):
            runner.resume(record["id"])
            return f"Missione {record['id']} ripresa dalla tappa {record['ledger']['cursor'] + 1}."
        await runner.stop(record["id"], str(reason or ""))
    except (engine.MissionUnavailable, engine.MissionRefused, runner.MissionBusy) as exc:
        return _failure(exc)
    return f"Missione {record['id']} fermata."
