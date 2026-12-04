import json
import re
from dataclasses import dataclass
from pathlib import Path

ID = re.compile(r"[a-z][a-z0-9_]{1,31}")
ENTRY = re.compile(r"[a-z][a-z0-9_.]{1,95}")
LANGS = ("it", "en", "fr", "es")
MAX_SUMMARY = 240
NEEDS = {"gpu_gb": 256.0, "cores": 512, "ram_gb": 4096.0}


class ManifestError(ValueError):
    pass


@dataclass(frozen=True)
class Manifest:
    id: str
    title: dict
    summary: str
    produces: tuple
    needs_gpu_gb: float
    needs_cores: int
    needs_ram_gb: float
    needs_network: bool
    latency_ms: float
    fidelity: float
    interactive: bool
    converts_to: tuple
    entry: str


def _number(raw, low: float, high: float, name: str) -> float:
    if isinstance(raw, bool) or not isinstance(raw, (int, float)) or not low <= raw <= high:
        raise ManifestError(f"engine_bad_{name}")
    return float(raw)


def _ids(raw, name: str) -> tuple:
    if not isinstance(raw, list) or len(raw) > 16 or not all(isinstance(i, str) and ID.fullmatch(i) for i in raw):
        raise ManifestError(f"engine_bad_{name}")
    return tuple(raw)


def parse(data) -> Manifest:
    if not isinstance(data, dict) or data.get("schema") != 1:
        raise ManifestError("engine_bad_schema")
    ident = data.get("id")
    if not isinstance(ident, str) or not ID.fullmatch(ident):
        raise ManifestError("engine_bad_id")
    title = data.get("title")
    if not isinstance(title, dict) or not all(isinstance(title.get(code), str) and title[code].strip() for code in LANGS):
        raise ManifestError("engine_bad_title")
    summary = " ".join(str(data.get("summary", "")).split())
    if not summary or len(summary) > MAX_SUMMARY:
        raise ManifestError("engine_bad_summary")
    needs = data.get("needs")
    if not isinstance(needs, dict) or not isinstance(needs.get("network"), bool):
        raise ManifestError("engine_bad_needs")
    entry = data.get("entry")
    if not isinstance(entry, str) or not ENTRY.fullmatch(entry):
        raise ManifestError("engine_bad_entry")
    return Manifest(
        id=ident,
        title={code: title[code].strip() for code in LANGS},
        summary=summary,
        produces=_ids(data.get("produces"), "produces"),
        needs_gpu_gb=_number(needs.get("gpu_gb", 0), 0, NEEDS["gpu_gb"], "gpu"),
        needs_cores=int(_number(needs.get("cores", 1), 1, NEEDS["cores"], "cores")),
        needs_ram_gb=_number(needs.get("ram_gb", 0), 0, NEEDS["ram_gb"], "ram"),
        needs_network=needs["network"],
        latency_ms=_number(data.get("latency_ms"), 1, 3_600_000, "latency"),
        fidelity=_number(data.get("fidelity"), 0, 1, "fidelity"),
        interactive=bool(data.get("interactive", False)),
        converts_to=_ids(data.get("converts_to", []), "converts"),
        entry=entry,
    )


def load(path: Path) -> Manifest:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ManifestError("engine_unreadable") from exc
    return parse(data)
