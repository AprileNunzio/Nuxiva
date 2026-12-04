import json

import native_module

MAX_EVENT = 65_536


def _call(name: str, *args: str) -> str:
    engine = native_module.feature(name)
    if engine is None:
        raise RuntimeError("meeting_native_missing")
    return engine(*args)


def apply(state: str, event: dict) -> str:
    raw = json.dumps(event, ensure_ascii=False, separators=(",", ":"))
    if len(raw) > MAX_EVENT:
        raise ValueError("meeting_too_large")
    return _call("meeting_apply", state, raw)


def next_turns(state: str) -> list[dict]:
    return json.loads(_call("meeting_next_turns", state))
