import json
import re
from functools import lru_cache
from pathlib import Path

from config import STATE_DIR

APPS = Path(__file__).with_name("apps")
IDENT = re.compile(r"[a-z][a-z0-9_]{1,31}")
PACKAGE = re.compile(r"[a-z0-9][a-z0-9+.-]{1,60}")
BINARY = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,40}")
EXT = re.compile(r"\.[a-z0-9_]{1,12}")
PLACEHOLDERS = frozenset({"{in}", "{out}", "{outdir}", "{inbase}"})
ARG = re.compile(r"[A-Za-z0-9_./:=,{}-]{1,120}")


class CatalogError(ValueError):
    pass


def _valid(app: dict) -> dict:
    drive = app.get("drive")
    install = app.get("install")
    ok = (isinstance(drive, dict) and isinstance(install, dict) and install.get("method") == "apt"
          and PACKAGE.fullmatch(str(install.get("package", ""))) and BINARY.fullmatch(str(app.get("binary", "")))
          and EXT.fullmatch(str(drive.get("input_ext", ""))) and EXT.fullmatch(str(drive.get("output_ext", "")))
          and isinstance(drive.get("args"), list) and all(ARG.fullmatch(str(a)) for a in drive["args"])
          and app.get("license") and isinstance(app.get("requires"), dict))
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


@lru_cache(maxsize=1)
def _builtin() -> dict[str, dict]:
    return _read(APPS, True)


def load_all() -> dict[str, dict]:
    return {**_read(user_dir(), False), **_builtin()}


def validate(app: dict) -> dict:
    return _valid(app)


def get(app_id: str) -> dict:
    app = load_all().get(str(app_id or ""))
    if app is None:
        raise CatalogError("app_unknown")
    return app
