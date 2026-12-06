import json
import re
from pathlib import Path

CATEGORIES = ("safety", "conversation", "personal", "home", "work", "media", "info", "system", "ambient")
MODES = ("min", "std", "max")
GRID_LIMITS = {"desktop": ((4, 12), (3, 8)), "mobile": ((2, 4), (4, 10))}
PRESETS = {
    "desktop": {
        "orbita": ((12, 8), (("z1", 0, 0, 3, 8), ("z2", 9, 0, 3, 8), ("z3", 3, 0, 6, 2), ("z4", 3, 6, 6, 2), ("core", 3, 2, 6, 4))),
        "griglia": ((12, 8), (("core", 4, 0, 4, 2), ("z1", 0, 2, 4, 6), ("z2", 4, 2, 4, 6), ("z3", 8, 2, 4, 6))),
        "laterali": ((12, 8), (("z1", 0, 0, 3, 8), ("z2", 9, 0, 3, 8), ("core", 3, 0, 6, 6), ("z3", 3, 6, 6, 2))),
        "pannello": ((12, 8), (("core", 0, 0, 5, 8), ("z1", 5, 0, 7, 4), ("z2", 5, 4, 7, 4))),
    },
    "mobile": {
        "pila": ((4, 10), (("core", 0, 0, 4, 3), ("z1", 0, 3, 4, 5), ("z2", 0, 8, 4, 2))),
        "duo": ((4, 10), (("core", 0, 0, 4, 3), ("z1", 0, 3, 2, 7), ("z2", 2, 3, 2, 7))),
        "striscia": ((4, 10), (("core", 0, 0, 4, 2), ("z1", 0, 2, 4, 2), ("z2", 0, 4, 4, 6))),
    },
}
DEFAULT_ZONES = {
    "desktop": {"z1": (("home", "std"), ("personal", "std")), "z2": (("info", "std"), ("media", "std"), ("work", "std")),
                "z3": (("safety", "std"), ("conversation", "std")), "z4": (("system", "min"), ("ambient", "min"))},
    "mobile": {"z1": tuple((c, "std") for c in ("safety", "home", "personal", "work", "info", "media", "conversation")),
               "z2": (("system", "min"), ("ambient", "min"))},
}
_AREA_ID = re.compile(r"^(core|z[1-8])$")
_MAX_AREAS = 9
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


def preset_side(device: str, name: str | None = None) -> dict:
    presets = PRESETS[device]
    (cols, rows), areas = presets[name if name in presets else next(iter(presets))]
    zone_ids = [a[0] for a in areas if a[0] != "core"]
    defaults = DEFAULT_ZONES[device]
    return {"grid": {"c": cols, "r": rows},
            "areas": [{"id": i, "x": x, "y": y, "w": w, "h": h} for i, x, y, w, h in areas],
            "zones": {z: [{"c": c, "m": m} for c, m in defaults.get(z, ())] for z in zone_ids}, "over": {}}


def _clamp(value, low: int, high: int, fallback: int) -> int:
    return value if isinstance(value, int) and not isinstance(value, bool) and low <= value <= high else fallback


def _areas(device: str, raw: dict, cols: int, rows: int):
    items = raw.get("areas") if isinstance(raw.get("areas"), list) else []
    taken: list = []
    out: list = []
    for item in items[:_MAX_AREAS]:
        if not isinstance(item, dict) or not isinstance(item.get("id"), str) or not _AREA_ID.match(item["id"]):
            continue
        x, y = _clamp(item.get("x"), 0, cols - 1, -1), _clamp(item.get("y"), 0, rows - 1, -1)
        w, h = _clamp(item.get("w"), 1, cols, 0), _clamp(item.get("h"), 1, rows, 0)
        if x < 0 or y < 0 or w < 1 or h < 1 or x + w > cols or y + h > rows or any(a["id"] == item["id"] for a in out):
            continue
        if any(x < a["x"] + a["w"] and a["x"] < x + w and y < a["y"] + a["h"] and a["y"] < y + h for a in out):
            continue
        out.append({"id": item["id"], "x": x, "y": y, "w": w, "h": h})
        taken.append(item["id"])
    if "core" not in taken or len(taken) < 2:
        return None
    return out


def _side(device: str, raw) -> dict:
    raw = raw if isinstance(raw, dict) else {}
    legacy = raw.get("preset") if raw.get("preset") in PRESETS[device] else None
    grid = raw.get("grid") if isinstance(raw.get("grid"), dict) else {}
    (cmin, cmax), (rmin, rmax) = GRID_LIMITS[device]
    cols, rows = _clamp(grid.get("c"), cmin, cmax, 0), _clamp(grid.get("r"), rmin, rmax, 0)
    areas = _areas(device, raw, cols, rows) if cols and rows else None
    if areas is None:
        base = preset_side(device, legacy)
        if not legacy and not raw.get("areas"):
            return base
        cols, rows, areas = base["grid"]["c"], base["grid"]["r"], base["areas"]
    ids = [a["id"] for a in areas if a["id"] != "core"]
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
    return {"grid": {"c": cols, "r": rows}, "areas": areas, "zones": zones, "over": over}


def clean_layout(raw) -> dict:
    raw = raw if isinstance(raw, dict) else {}
    return {"v": 2, "desktop": _side("desktop", raw.get("desktop")), "mobile": _side("mobile", raw.get("mobile"))}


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
