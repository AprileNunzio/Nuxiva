import json
import re
from functools import lru_cache
from pathlib import Path

from config import STATE_DIR

APPS = Path(__file__).with_name("apps")
LIBRARY = Path(__file__).with_name("library")
IDENT = re.compile(r"[a-z][a-z0-9_]{1,31}")
PACKAGE = re.compile(r"[a-z0-9][a-z0-9+.-]{1,60}")
BINARY = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,40}")
EXT = re.compile(r"\.[a-z0-9_]{1,12}")
PLACEHOLDERS = frozenset({"{in}", "{out}", "{outdir}", "{inbase}"})
ARG = re.compile(r"[A-Za-z0-9_./:=,{}-]{1,120}")
TEXT_LIMITS = {"name": 80, "summary": 240, "guide": 480, "usage": 480, "example": 4000, "homepage": 200}


class CatalogError(ValueError):
    pass


def _drive_valid(drive) -> bool:
    return (isinstance(drive, dict) and EXT.fullmatch(str(drive.get("input_ext", ""))) and EXT.fullmatch(str(drive.get("output_ext", "")))
            and isinstance(drive.get("args"), list) and all(ARG.fullmatch(str(a)) for a in drive["args"]))


def _text_valid(app: dict) -> bool:
    deps = app.get("dependencies", [])
    return (all(isinstance(app.get(key, ""), str) and len(app.get(key, "")) <= limit for key, limit in TEXT_LIMITS.items())
            and isinstance(deps, list) and len(deps) <= 16 and all(PACKAGE.fullmatch(str(d)) for d in deps)
            and (not app.get("category") or IDENT.fullmatch(str(app["category"]))))


def _valid(app: dict) -> dict:
    drive = app.get("drive")
    install = app.get("install")
    requires = app.get("requires")
    ok = (isinstance(app, dict) and isinstance(install, dict) and install.get("method") == "apt"
          and PACKAGE.fullmatch(str(install.get("package", ""))) and BINARY.fullmatch(str(app.get("binary", "")))
          and (drive is None or _drive_valid(drive)) and app.get("license") and isinstance(requires, dict)
          and all(isinstance(requires.get(key, 0), int) and 0 <= requires.get(key, 0) <= 1_000_000 for key in ("disk_mb", "ram_mb"))
          and _text_valid(app))
    if not ok:
        raise CatalogError("app_invalid")
    return app


def user_dir() -> Path:
    return Path(STATE_DIR) / "software" / "apps"


def _read(folder: Path, strict: bool) -> dict[str, dict]:
    found = {}
    for path in sorted(folder.glob("*.json")) if folder.is_dir() else []:
        try:
            app = _valid(json.loads(path.read_text(encoding="utf-8")))
            if app.get("id") != path.stem or not IDENT.fullmatch(path.stem):
                raise CatalogError("app_invalid")
        except (OSError, ValueError, CatalogError):
            if strict:
                raise
            continue
        found[path.stem] = app
    return found


def _library() -> dict[str, dict]:
    found = {}
    for path in sorted(LIBRARY.glob("*/*.json")):
        category = path.parent.name
        group = json.loads(path.read_text(encoding="utf-8"))
        if group.get("category") != category:
            raise CatalogError("app_invalid")
        for app in group["apps"]:
            if not IDENT.fullmatch(str(app.get("id", ""))) or app.get("category") != category or app["id"] in found:
                raise CatalogError("app_invalid")
            found[app["id"]] = _valid(app)
    return found


@lru_cache(maxsize=1)
def _builtin() -> dict[str, dict]:
    apps = _read(APPS, True)
    for app_id, app in _library().items():
        if app_id in apps:
            raise CatalogError("app_invalid")
        apps[app_id] = app
    return apps


@lru_cache(maxsize=1)
def categories() -> dict[str, dict]:
    return json.loads((LIBRARY / "categories.json").read_text(encoding="utf-8"))


def load_all() -> dict[str, dict]:
    return {**_read(user_dir(), False), **_builtin()}


def validate(app: dict) -> dict:
    return _valid(app)


def get(app_id: str) -> dict:
    app = load_all().get(str(app_id or ""))
    if app is None:
        raise CatalogError("app_unknown")
    return app
