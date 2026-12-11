import re
from pathlib import Path

from agenti.desktop.curator import clean_dwell, clean_hours
from agenti.desktop.bundle import latest_mtime

SIZES = ("s", "m", "l", "full")
TONES = ("cyan", "green", "blue", "violet", "amber", "red")
REFRESH_MIN, REFRESH_MAX = 1, 86400
CATEGORIES = ("safety", "conversation", "personal", "home", "work", "media", "info", "system", "ambient")
MEDIA = ("audio", "video")
SIMPLE_MODES = ("collapse", "open")
ICON_RE = re.compile(r"^[a-z0-9_]{1,24}$")
FLAGS = ("essential", "urgent", "overlay", "personal", "standalone", "sticky", "immersive")


def clamp_refresh(value) -> int | None:
    if value in (None, "", False):
        return None
    try:
        seconds = int(value)
    except (TypeError, ValueError):
        return None
    return max(REFRESH_MIN, min(REFRESH_MAX, seconds))


def clean_cost(raw) -> dict | None:
    if not isinstance(raw, dict):
        return None
    out = {}
    for key in ("gpu", "cpu"):
        try:
            out[key] = max(0.5, min(8.0, float(raw.get(key, 2))))
        except (TypeError, ValueError):
            out[key] = 2.0
    return out


def clean_simple(raw) -> dict:
    raw = raw if isinstance(raw, dict) else {}
    icon = raw.get("icon") if isinstance(raw.get("icon"), str) and ICON_RE.match(raw["icon"]) else "info"
    mode = raw.get("mode") if raw.get("mode") in SIMPLE_MODES else "open"
    return {"icon": icon, "mode": mode}


LEVEL_RE = re.compile(r"^[a-z]{1,16}$")
MAX_LEVELS = 8


def clean_levels(raw) -> dict:
    if not isinstance(raw, dict):
        return {}
    out = {}
    for name, spec in list(raw.items())[:MAX_LEVELS]:
        if not isinstance(name, str) or not LEVEL_RE.match(name) or not isinstance(spec, dict):
            continue
        level = {}
        if isinstance(spec.get("priority"), int) and not isinstance(spec.get("priority"), bool):
            level["priority"] = max(0, min(100, spec["priority"]))
        if isinstance(spec.get("ttl"), (int, float)) and not isinstance(spec.get("ttl"), bool) and spec["ttl"] > 0:
            level["ttl"] = min(float(spec["ttl"]), float(REFRESH_MAX))
        if spec.get("tone") in TONES:
            level["tone"] = spec["tone"]
        if isinstance(spec.get("essential"), bool):
            level["essential"] = spec["essential"]
        out[name] = level
    return out


def level_of(m: dict, data) -> tuple[str | None, dict]:
    levels = m.get("levels") or {}
    level = data.get("level") if isinstance(data, dict) else None
    return (level, levels[level]) if isinstance(level, str) and level in levels else (None, {})


def level_look(m: dict, level) -> dict:
    spec = (m.get("levels") or {}).get(level) if isinstance(level, str) else None
    return {k: v for k, v in (spec or {}).items() if k in ("tone", "essential")}


def normalize(m: dict, folder: Path, system_dirs: tuple[Path, ...]) -> None:
    m["priority"] = max(0, min(100, int(m.get("priority", 50))))
    m["size"] = m.get("size") if m.get("size") in SIZES else "m"
    m.setdefault("icon", "▣")
    m.setdefault("description", "")
    m.setdefault("intents", [])
    m.setdefault("replaces", [])
    m["chrome"] = m.get("chrome", True) is not False
    for flag in FLAGS:
        m[flag] = m.get(flag) is True
    m["category"] = m.get("category") if m.get("category") in CATEGORIES else "info"
    m["media"] = m.get("media") if m.get("media") in MEDIA else None
    m["exclusive"] = m.get("exclusive") if m.get("exclusive") in MEDIA else None
    m["simple"] = clean_simple(m.get("simple"))
    m["tone"] = m.get("tone") if m.get("tone") in TONES else "cyan"
    m["refresh"] = clamp_refresh(m.get("refresh"))
    m["dwell"] = clean_dwell(m.get("dwell"))
    m["hours"] = clean_hours(m.get("hours"))
    m["cost"] = clean_cost(m.get("cost"))
    m["levels"] = clean_levels(m.get("levels"))
    m["source"] = "system" if any(folder.is_relative_to(d) for d in system_dirs) else (m.get("source") if m.get("source") in ("ai", "user") else "user")
    m["dir"] = str(folder)
    m["has_css"] = (folder / "widget.css").exists()
    m["rev"] = str(int(latest_mtime(folder)))
