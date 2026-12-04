import json
import time
from pathlib import Path

import httpx

from agenti.hands.holo import hd
from agenti.hands.holo.bench import score

LANG_NAMES = {"it": "Italian", "en": "English", "fr": "French", "es": "Spanish"}
FAILURES = (ValueError, TypeError, RuntimeError, OSError, TimeoutError, httpx.HTTPError)
MAX_SUBJECTS = 200
INVENT = (
    "Invent {count} different requests that a person could make to a universal assistant asking it to show, build or explain something "
    "in 3D, written in {lang}. Cover very different kinds of subjects: things made by people, living beings, natural phenomena, "
    "abstract systems, places, mechanisms at several scales from molecules to galaxies. Never repeat a subject and avoid the most "
    "obvious ones. Reply with ONE JSON object only: {{\"subjects\":[\"short noun phrase\"]}}."
)


def from_file(path: str) -> list[str]:
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    items = data.get("subjects") if isinstance(data, dict) else data
    if not isinstance(items, list):
        raise ValueError("bench_bad_subjects")
    return _clean(items)


def _clean(items: list) -> list[str]:
    seen: dict[str, str] = {}
    for item in items:
        text = " ".join(str(item).split())[:80]
        if text:
            seen.setdefault(text.lower(), text)
    return list(seen.values())[:MAX_SUBJECTS]


async def invent(count: int, lang: str, generate=None) -> list[str]:
    if generate is None:
        from agenti.brain.llm import generate
    system = INVENT.format(count=max(1, min(count, MAX_SUBJECTS)), lang=LANG_NAMES.get(lang, "Italian"))
    reply = await generate("go", as_json=True, max_tokens=2000, temperature=0.9, kind="chat", system=system, component="holo_bench", timeout=120)
    items = reply.get("subjects") if isinstance(reply, dict) else None
    if not isinstance(items, list):
        raise ValueError("bench_bad_subjects")
    return _clean(items)


async def one(subject: str, lang: str, design=hd.design) -> dict:
    started = time.monotonic()
    try:
        scene = await design(subject, lang)
    except FAILURES as exc:
        return {"subject": subject, "ok": False, "error": type(exc).__name__, "seconds": round(time.monotonic() - started, 2)}
    metrics = score.measure(scene)
    return {"subject": subject, "ok": True, "seconds": round(time.monotonic() - started, 2), "metrics": metrics, "score": score.score(metrics)}


async def run(subjects: list[str], lang: str = "it", design=hd.design) -> dict:
    rows = [await one(subject, lang, design) for subject in subjects]
    return {"summary": score.summarize(rows), "rows": rows}
