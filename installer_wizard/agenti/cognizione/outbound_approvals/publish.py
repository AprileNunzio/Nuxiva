import os
import re
import shutil
import stat
import time
from pathlib import Path
from typing import Any, Dict

from config import STATE_DIR, env_get

SITE_ID = re.compile(r"^\d{8}-\d{6}-[0-9a-f]{8}$")
PART = re.compile(r"^[A-Za-z0-9._@-]{1,128}$")
MAX_FILES = 2000
MAX_BYTES = 256 << 20
KEEP = 5
KINDS = {"site": "sites", "webapp": "webapps"}


class PublishError(Exception):
    pass


def build_root() -> Path:
    override = env_get("NUXIVA_BUILD_DATA", "")
    if override and os.path.isabs(override):
        return Path(override)
    from server.config.env import settings
    return Path(settings.DATA_DIR).resolve()


def publish_root() -> Path:
    override = env_get("NUXIVA_SITES_ROOT", "")
    base = Path(override) if override and os.path.isabs(override) else Path(STATE_DIR) / "published"
    base.mkdir(parents=True, exist_ok=True, mode=0o755)
    if base.is_symlink() or not base.is_dir():
        raise PublishError("publish_root_unsafe")
    return base


def source_of(payload: Dict[str, Any]) -> tuple[str, Path]:
    kind = "webapp" if "stack" in payload else "site"
    identifier = str(payload.get("project_id" if kind == "webapp" else "site_id", ""))
    if not SITE_ID.match(identifier):
        raise PublishError("invalid_site_id")
    folder = build_root() / KINDS[kind] / identifier
    if folder.is_symlink() or not folder.is_dir():
        raise PublishError("build_missing")
    return identifier, folder


def inventory(folder: Path) -> list[Path]:
    found: list[Path] = []
    total = 0
    for current, names, files in os.walk(folder, followlinks=False):
        names[:] = [n for n in names if n != ".git"]
        for name in [*names, *files]:
            if not PART.match(name):
                raise PublishError("unsafe_name")
        for name in files:
            path = Path(current) / name
            info = path.lstat()
            if not stat.S_ISREG(info.st_mode):
                raise PublishError("unsafe_entry")
            total += info.st_size
            found.append(path)
        if len(found) > MAX_FILES or total > MAX_BYTES:
            raise PublishError("too_large")
    if not found:
        raise PublishError("empty_build")
    return found


def _declared(payload: Dict[str, Any], folder: Path, files: list[Path]) -> None:
    names = payload.get("files")
    if "stack" in payload or not isinstance(names, list):
        return
    if sorted(str(n) for n in names) != sorted(str(p.relative_to(folder)) for p in files):
        raise PublishError("files_mismatch")


def release(identifier: str, folder: Path, files: list[Path]) -> Path:
    home = publish_root() / identifier
    releases = home / "releases"
    releases.mkdir(parents=True, exist_ok=True, mode=0o755)
    stamp = releases / f"{time.time_ns():020d}"
    stamp.mkdir(mode=0o755)
    try:
        for path in files:
            target = stamp / path.relative_to(folder)
            target.parent.mkdir(parents=True, exist_ok=True, mode=0o755)
            shutil.copyfile(path, target, follow_symlinks=False)
            target.chmod(0o644)
    except OSError:
        shutil.rmtree(stamp, ignore_errors=True)
        raise PublishError("copy_failed")
    return stamp


def switch(home: Path, stamp: Path) -> None:
    link = home / "current"
    temporary = home / f".current-{os.getpid()}"
    temporary.unlink(missing_ok=True)
    temporary.symlink_to(stamp)
    os.replace(temporary, link)


def prune(releases: Path) -> None:
    for old in sorted(p for p in releases.iterdir() if p.is_dir())[:-KEEP]:
        shutil.rmtree(old, ignore_errors=True)


def run(payload: Dict[str, Any]) -> Dict[str, Any]:
    identifier, folder = source_of(payload)
    files = inventory(folder)
    _declared(payload, folder, files)
    stamp = release(identifier, folder, files)
    home = stamp.parent.parent
    switch(home, stamp)
    prune(stamp.parent)
    return {"site_id": identifier, "path": str(home / "current"), "files": len(files)}
