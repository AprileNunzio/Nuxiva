import json

import native_module

MAX_REQUEST = 65_536


def check(request) -> dict:
    engine = native_module.feature("mech_evaluate")
    if engine is None:
        raise RuntimeError("mech_native_missing")
    raw = request if isinstance(request, str) else json.dumps(request, ensure_ascii=False, separators=(",", ":"))
    if len(raw) > MAX_REQUEST:
        raise ValueError("mech_too_large")
    return json.loads(engine(raw))
