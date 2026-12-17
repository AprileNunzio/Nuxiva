import importlib.util
import json
import logging
from pathlib import Path

import native_module
from agenti import _widget_check
from agenti.store.declarative_source import SPEC_FILE, DeclarativeSource, SpecError, load_spec
from provider_config import clean_config

log = logging.getLogger("nuxiva.widgets")
SOURCE_FILE = "source.py"
DECLARATIVE_FILE = SPEC_FILE


def register_categories(found: dict[str, dict]) -> int:
    register = native_module.feature("display_register_widgets")
    if register is None:
        return 0
    try:
        return int(register(json.dumps({wid: m.get("category", "info") for wid, m in found.items()})))
    except ValueError as exc:
        log.error("Categorie dei widget non registrate nel motore nativo: %s", exc)
        return 0


def report_conformance(manifest: dict, folder: Path) -> list[dict]:
    if manifest.get("source") != "system":
        return []
    issues = _widget_check.inspect_best(folder)
    for issue in issues:
        log.warning("Widget %s non conforme: %s %s", manifest.get("id"), issue["field"], issue["code"])
    return issues


def item_fields(m: dict) -> dict:
    return {"size": m["size"], "name": m["name"], "icon": m["icon"], "rev": m["rev"], "css": m["has_css"],
            "chrome": m.get("chrome", True), "essential": m.get("essential", False), "urgent": m.get("urgent", False),
            "tone": m.get("tone", "cyan"), "overlay": m.get("overlay", False), "sticky": bool(m.get("sticky")),
            "immersive": bool(m.get("immersive")), "personal": m.get("personal", False),
            "sensitivity": m.get("sensitivity"), "guest_safe": bool(m.get("guest_safe")),
            "category": m.get("category", "info"), "media": m.get("media"), "exclusive": m.get("exclusive"),
            "simple": m.get("simple"), "screen_role": m.get("screen_role"),
            "dwell": m.get("dwell"), "hours": m.get("hours")}


def _declarative_source(m: dict):
    path = Path(m["dir"]) / DECLARATIVE_FILE
    if not path.is_file():
        return None
    try:
        spec = load_spec(path, clean_config(m.get("config"))["params"])
    except SpecError as exc:
        log.warning("Fonte dichiarativa del widget %s non valida: %s", m.get("id"), exc)
        return None
    params = clean_config(m.get("config"))["params"]
    return DeclarativeSource(f"widget/{m['id']}", spec, {name: item["default"] for name, item in params.items()})


def _load_source(m: dict):
    path = Path(m["dir"]) / SOURCE_FILE
    if m.get("source") != "system":
        return _declarative_source(m)
    if path.is_symlink() or not path.is_file():
        return _declarative_source(m)
    spec = importlib.util.spec_from_file_location(f"nuxiva_widget_source_{m['id']}", path)
    if spec is None or spec.loader is None:
        return None
    module = importlib.util.module_from_spec(spec)
    try:
        spec.loader.exec_module(module)
    except Exception:
        log.exception("Sorgente del widget %s non caricata", m["id"])
        return None
    fn = getattr(module, "source", None)
    return fn if callable(fn) else None


def attach_sources(found: dict[str, dict], sources: dict) -> None:
    for wid, m in found.items():
        if m.get("bind") and m["bind"] != wid:
            continue
        fn = sources.get(wid) or _load_source(m)
        if fn is not None:
            sources[wid] = fn
            m["bind"] = wid


def install_catalog(found: dict[str, dict], sources: dict) -> None:
    register_categories(found)
    attach_sources(found, sources)
