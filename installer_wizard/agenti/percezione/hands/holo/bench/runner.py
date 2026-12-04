import json
import time
from pathlib import Path

from agenti.hands.holo import hd
from agenti.hands.holo.bench import score

FOLDER = Path(__file__).resolve().parent
FAILURES = (ValueError, TypeError, RuntimeError, OSError, TimeoutError)


def subjects() -> list[str]:
    return json.loads((FOLDER / "subjects.json").read_text(encoding="utf-8"))["subjects"]


async def one(subject: str, lang: str, design=hd.design) -> dict:
    started = time.monotonic()
    try:
        scene = await design(subject, lang)
    except FAILURES as exc:
        return {"subject": subject, "ok": False, "error": type(exc).__name__, "seconds": round(time.monotonic() - started, 2)}
    metrics = score.measure(scene)
    return {"subject": subject, "ok": True, "seconds": round(time.monotonic() - started, 2), "metrics": metrics, "score": score.score(metrics)}


async def run(lang: str = "it", limit: int = 0, design=hd.design) -> dict:
    chosen = subjects()[: limit or None]
    rows = [await one(subject, lang, design) for subject in chosen]
    return {"summary": score.summarize(rows), "rows": rows}
