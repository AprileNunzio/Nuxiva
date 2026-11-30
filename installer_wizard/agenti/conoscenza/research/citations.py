import json
import logging
import re
from functools import lru_cache
from pathlib import Path

import native_core

from agenti.research import service, snapshots

log = logging.getLogger("nuxiva.research.citations")
TOOL = "web_research"
CHECK = "citation_check"
SOURCE_LINE = re.compile(r"^ {3}(https?://\S+)$", re.M)
MAX_SOURCES = 16
LANGUAGE = Path(__file__).with_name("language")


def sources_of(steps: list[dict]) -> list[str]:
    urls: list[str] = []
    for step in steps:
        if step.get("tool") == TOOL and not str(step.get("result", "")).startswith(("ERRORE", "NEGATO")):
            urls.extend(SOURCE_LINE.findall(str(step.get("result", ""))))
    return urls[:MAX_SOURCES]


def review(answer: str, steps: list[dict]) -> list[dict]:
    urls = sources_of(steps)
    if not urls:
        return []
    check = native_core.symbol("cite_check")
    if check is None:
        native_core.python_fallback("citazioni")
        return []
    texts = [snapshots.get(url) for url in urls]
    try:
        report = json.loads(check(answer, json.dumps(texts, ensure_ascii=False)))
    except ValueError as exc:
        log.warning("Controllo citazioni non eseguito: %s", exc)
        return []
    return [c for c in report["citations"] if c["verdict"] in ("not_found", "bad_index")]


def feedback(failing: list[dict]) -> str:
    listed = "; ".join(f"«{c['quote']}»" if c.get("quote") else f"[{c['index']}]" for c in failing[:8])
    return (f"ERRORE: queste citazioni non si trovano nelle fonti lette o indicano una fonte inesistente: {listed}. "
            "Riscrivi la risposta citando solo frasi presenti negli estratti, oppure senza virgolette.")


def strip(answer: str, failing: list[dict]) -> str:
    cleaned = answer
    for citation in failing:
        if citation.get("quote"):
            body = re.escape(citation["quote"])
            cleaned = re.sub(rf"[«“\"]\s*{body}\s*[»”\"](\s*\[\d{{1,3}}\])?", "", cleaned)
        else:
            cleaned = cleaned.replace(f"[{citation['index']}]", "")
    return re.sub(r"[ \t]{2,}", " ", cleaned).strip()


@lru_cache(maxsize=4)
def _messages(lang: str) -> dict:
    path = LANGUAGE / f"{lang}.json"
    if not path.exists():
        path = LANGUAGE / "en.json"
    return json.loads(path.read_text(encoding="utf-8")).get("messages", {})


def removed_note() -> str:
    return _messages(service.language()).get("citation_removed", "citation_removed")


def settle(answer: str, steps: list[dict]) -> tuple[str, bool]:
    failing = review(answer, steps)
    if not failing:
        return answer, False
    if not any(step.get("tool") == CHECK for step in steps):
        steps.append({"tool": CHECK, "args": {}, "result": feedback(failing)})
        return answer, True
    return f"{strip(answer, failing)} {removed_note()}".strip(), False
