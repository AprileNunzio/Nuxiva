import logging
from pathlib import Path

from agenti.engines.contract import Manifest, ManifestError, load

log = logging.getLogger("nuxiva.engines")
FOLDER = Path(__file__).resolve().parent
NAME = "engine.json"


def discover(root: Path = FOLDER) -> dict[str, Manifest]:
    found: dict[str, Manifest] = {}
    for path in sorted(root.glob(f"*/{NAME}")):
        try:
            manifest = load(path)
        except ManifestError as exc:
            log.warning("motore %s ignorato: %s", path.parent.name, exc)
            continue
        if manifest.id != path.parent.name or manifest.id in found:
            log.warning("motore %s ignorato: nome cartella e id diversi o doppio", path.parent.name)
            continue
        found[manifest.id] = manifest
    return found


def describe(engines: dict[str, Manifest], lang: str = "en") -> list[dict]:
    return [
        {"id": m.id, "title": m.title.get(lang, m.title["en"]), "summary": m.summary, "produces": list(m.produces),
         "fidelity": m.fidelity, "latency_ms": m.latency_ms, "interactive": m.interactive, "converts_to": list(m.converts_to)}
        for m in engines.values()
    ]


def switch_path(engines: dict[str, Manifest], source: str, target: str) -> list[str]:
    if source not in engines or target not in engines:
        return []
    queue, seen = [[source]], {source}
    while queue:
        route = queue.pop(0)
        if route[-1] == target:
            return route
        for nxt in engines[route[-1]].converts_to:
            if nxt in engines and nxt not in seen:
                seen.add(nxt)
                queue.append([*route, nxt])
    return []
