import json
from functools import lru_cache
from pathlib import Path

LANGUAGE = Path(__file__).resolve().parent / "language"
BASE = "en"


@lru_cache(maxsize=16)
def words(lang: str) -> dict:
    code = (lang or BASE).split("-")[0].split("_")[0].lower()
    path = LANGUAGE / f"{code}.json"
    if not code.isalpha() or not path.exists():
        path = LANGUAGE / f"{BASE}.json"
    return json.loads(path.read_text(encoding="utf-8"))


def _line(outcome: dict, table: dict) -> str:
    status = outcome["status"]
    if status in ("done", "awaiting"):
        return str((outcome.get("result") or {}).get("reply") or "").strip() or table["empty"].format(task=outcome["text"])
    return table[status].format(task=outcome["text"])


def reply(outcomes: list[dict], lang: str, voice: bool) -> str:
    table = words(lang)
    lines = [_line(o, table) for o in outcomes if o["status"] != "deferred"]
    later = [o["text"] for o in outcomes if o["status"] == "deferred"]
    if later:
        lines.append(table["deferred"].format(tasks=table["joiner"].join(later)))
    return (" " if voice else "\n\n").join(line for line in lines if line)


def ui(outcomes: list[dict]) -> dict:
    for outcome in outcomes:
        shown = (outcome.get("result") or {}).get("ui")
        if isinstance(shown, dict) and shown.get("mode", "face") != "face":
            return dict(shown)
    return {"mode": "face"}


def public(outcomes: list[dict]) -> list[dict]:
    rows = []
    for outcome in outcomes:
        result = outcome.get("result") or {}
        rows.append({"id": outcome["id"], "text": outcome["text"], "kind": outcome["kind"], "status": outcome["status"],
                     "intent": result.get("intent", ""), "agent": str(result.get("agent", ""))[:120],
                     "elapsed_ms": int(result.get("elapsed_ms") or 0)})
    return rows
