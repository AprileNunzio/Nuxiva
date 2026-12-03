import json

import native_core

SYMBOL = "deck_decide"


def available() -> bool:
    if native_core.symbol(SYMBOL) is None:
        native_core.python_fallback("deck")
        return False
    return True


def decide(request: dict, config: dict | None = None) -> dict:
    raw = json.dumps(request, ensure_ascii=False, separators=(",", ":"))
    tuned = json.dumps(config, separators=(",", ":")) if config else ""
    return json.loads(native_core.symbol(SYMBOL)(raw, tuned))
