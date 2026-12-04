import json

from agenti.reasoning import state

PATH = state.ROOT / "mission.json"
NO_STEPS = '{"steps":[]}'


def load() -> str | None:
    return state.read_file(PATH)


def save(raw: str) -> None:
    state.engine().mission_admit(raw, NO_STEPS)
    state.write_file(PATH, raw)


def clear() -> None:
    PATH.unlink(missing_ok=True)


def admit(plan: dict) -> dict | None:
    raw = load()
    if raw is None:
        return None
    verdict = json.loads(state.engine().mission_admit(raw, json.dumps(plan)))
    return None if verdict["ok"] else verdict


def judge(plan: dict, report: dict) -> dict | None:
    raw = load()
    if raw is None:
        return None
    steps = [[s["step"], s["status"], s.get("evidence", "")] for s in report["steps"]]
    verdict = json.loads(state.engine().mission_judge(raw, json.dumps(plan), json.dumps(steps)))
    return None if verdict["met"] else verdict
