import json

import native_module

MAX_REQUEST = 65_536


def check(request, allowed: frozenset[str]) -> dict:
    engine = native_module.feature("eng_evaluate")
    if engine is None:
        raise RuntimeError("eng_native_missing")
    raw = request if isinstance(request, str) else json.dumps(request, ensure_ascii=False, separators=(",", ":"))
    if len(raw) > MAX_REQUEST:
        raise ValueError("eng_too_large")
    try:
        kind = json.loads(raw).get("kind")
    except (ValueError, AttributeError) as exc:
        raise ValueError("eng_bad_json") from exc
    if kind not in allowed:
        raise ValueError("eng_bad_kind")
    return json.loads(engine(raw))


def export_kicad(request) -> tuple[str, dict]:
    engine = native_module.feature("eng_export_kicad")
    if engine is None:
        raise RuntimeError("eng_native_missing")
    raw = request if isinstance(request, str) else json.dumps(request, ensure_ascii=False, separators=(",", ":"))
    if len(raw) > MAX_REQUEST:
        raise ValueError("eng_too_large")
    text, report = engine(raw)
    return str(text), json.loads(report)
