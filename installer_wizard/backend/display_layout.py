import json
import re
from pathlib import Path

CATEGORIES = ("safety", "conversation", "personal", "home", "work", "media", "info", "system", "ambient")
MODES = ("min", "std", "max")
PRESETS = {
    "desktop": {"orbita": ("left", "right", "top", "bottom"), "griglia": ("c1", "c2", "c3"), "laterali": ("left", "right", "bottom"), "pannello": ("r1", "r2")},
    "mobile": {"pila": ("a", "b"), "duo": ("a", "b"), "striscia": ("a", "b")},
}
_WIDGET_ID = re.compile(r"^[a-z0-9_]{1,48}$")
_TEMPLATE_ID = re.compile(r"^[a-z][a-z0-9_]{1,31}$")
_INDEX = Path(__file__).resolve().parent.parent / "web" / "display" / "templates" / "index.json"
_MAX_ZONE_ITEMS = 12
_MAX_OVERRIDES = 400


def available_templates() -> list[str]:
    try:
        data = json.loads(_INDEX.read_text(encoding="utf-8"))
        return [t for t in data.get("templates", []) if isinstance(t, str) and _TEMPLATE_ID.match(t)]
    except (OSError, ValueError, AttributeError):
        return []


def default_template() -> str:
    try:
        value = json.loads(_INDEX.read_text(encoding="utf-8")).get("default", "")
        return value if isinstance(value, str) and _TEMPLATE_ID.match(value) else ""
    except (OSError, ValueError, AttributeError):
        return ""


def clean_template(value) -> str:
    if isinstance(value, str) and value in available_templates():
        return value
    return ""


def _entry(raw, seen: set):
    if not isinstance(raw, dict):
        return None
    cat = raw.get("c")
    if cat not in CATEGORIES or cat in seen:
        return None
    seen.add(cat)
    mode = raw.get("m")
    return {"c": cat, "m": mode if mode in MODES else "std"}


def _side(device: str, raw) -> dict:
    raw = raw if isinstance(raw, dict) else {}
    presets = PRESETS[device]
    preset = raw.get("preset") if raw.get("preset") in presets else next(iter(presets))
    ids = presets[preset]
    source = raw.get("zones") if isinstance(raw.get("zones"), dict) else {}
    seen: set = set()
    zones = {}
    for zone in ids:
        items = source.get(zone)
        zones[zone] = [e for e in (_entry(i, seen) for i in (items[:_MAX_ZONE_ITEMS] if isinstance(items, list) else [])) if e]
    over = {}
    raw_over = raw.get("over") if isinstance(raw.get("over"), dict) else {}
    for wid in list(raw_over)[:_MAX_OVERRIDES]:
        item = raw_over[wid]
        if not isinstance(wid, str) or not _WIDGET_ID.match(wid) or not isinstance(item, dict):
            continue
        out = {}
        if item.get("m") in MODES:
            out["m"] = item["m"]
        if item.get("h") is True:
            out["h"] = True
        if item.get("z") in ids:
            out["z"] = item["z"]
        if out:
            over[wid] = out
    return {"preset": preset, "zones": zones, "over": over}


def clean_layout(raw) -> dict:
    raw = raw if isinstance(raw, dict) else {}
    return {"v": 1, "desktop": _side("desktop", raw.get("desktop")), "mobile": _side("mobile", raw.get("mobile"))}


_SLUG = re.compile(r"^[a-z0-9_]{2,32}$")
_MAX_TEMPLATES = 30
CUSTOM_PREFIX = "custom:"


def _store_path(base: Path) -> Path:
    return base / "display_templates.json"


def load_custom(base: Path) -> dict:
    try:
        data = json.loads(_store_path(base).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    if not isinstance(data, dict):
        return {}
    out = {}
    for slug, item in list(data.items())[:_MAX_TEMPLATES]:
        if isinstance(slug, str) and _SLUG.match(slug) and isinstance(item, dict):
            out[slug] = {"name": _name(item.get("name"), slug), "layout": clean_layout(item.get("layout"))}
    return out


def _name(value, fallback: str) -> str:
    text = value.strip()[:40] if isinstance(value, str) else ""
    return text or fallback


def _write(base: Path, data: dict) -> None:
    path = _store_path(base)
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, indent=2, ensure_ascii=False), encoding="utf-8")
    tmp.replace(path)


def save_custom(base: Path, slug: str, name, layout) -> dict:
    if not isinstance(slug, str) or not _SLUG.match(slug):
        raise ValueError("slug")
    data = load_custom(base)
    if slug not in data and len(data) >= _MAX_TEMPLATES:
        raise ValueError("limit")
    data[slug] = {"name": _name(name, slug), "layout": clean_layout(layout)}
    _write(base, data)
    return data


def delete_custom(base: Path, slug: str) -> dict:
    data = load_custom(base)
    if data.pop(slug, None) is None:
        raise KeyError(slug)
    _write(base, data)
    return data


def resolve(base: Path, value: str) -> tuple[str, dict | None]:
    value = (value or "").strip()
    if value.startswith(CUSTOM_PREFIX):
        item = load_custom(base).get(value[len(CUSTOM_PREFIX):])
        if item:
            return "personale", item["layout"]
        return "", None
    return clean_template(value), None
