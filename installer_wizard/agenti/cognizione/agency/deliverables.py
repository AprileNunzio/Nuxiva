import mimetypes
from pathlib import Path

from agenti.agency import workspace

MAX_FILES = 150
MAX_PREVIEW_BYTES = 128 * 1024
SKIP_DIRS = frozenset({".git", "__pycache__", "node_modules", ".venv", "venv", ".pytest_cache"})

EXT_KIND = {
    ".glb": "model3d", ".gltf": "model3d", ".stl": "model3d", ".obj": "model3d", ".ply": "model3d",
    ".html": "web", ".htm": "web",
    ".png": "image", ".jpg": "image", ".jpeg": "image", ".webp": "image", ".gif": "image", ".svg": "image",
    ".md": "document", ".txt": "document", ".csv": "document", ".json": "document", ".pdf": "document",
    ".py": "code", ".js": "code", ".ts": "code", ".tsx": "code", ".css": "code",
    ".ino": "code", ".cpp": "code", ".c": "code", ".h": "code", ".rs": "code", ".sh": "code", ".sql": "code",
}

KIND_ORDER = {"model3d": 0, "web": 1, "image": 2, "document": 3, "code": 4}

SAFE_MIME = {
    ".html": "text/html; charset=utf-8",
    ".htm": "text/html; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".js": "application/javascript; charset=utf-8",
    ".json": "application/json; charset=utf-8",
    ".svg": "image/svg+xml",
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".webp": "image/webp",
    ".gif": "image/gif",
    ".pdf": "application/pdf",
    ".glb": "model/gltf-binary",
    ".gltf": "model/gltf+json",
    ".stl": "model/stl",
    ".obj": "text/plain; charset=utf-8",
    ".md": "text/markdown; charset=utf-8",
    ".csv": "text/csv; charset=utf-8",
    ".txt": "text/plain; charset=utf-8",
}


def kind_of(path: Path) -> str:
    return EXT_KIND.get(path.suffix.lower(), "document")


def mime_for(path: Path) -> str:
    ext = path.suffix.lower()
    if ext in SAFE_MIME:
        return SAFE_MIME[ext]
    guessed, _ = mimetypes.guess_type(path.name)
    return guessed or "application/octet-stream"


def resolve(folder: str, relative: str) -> Path:
    if not folder or not isinstance(relative, str):
        raise workspace.WorkspaceError("invalid path")
    base = workspace.folder(folder)
    parts = [p for p in relative.replace("\\", "/").split("/") if p]
    if not parts or any(p in (".", "..") or p.startswith(".") for p in parts):
        raise workspace.WorkspaceError("invalid path")
    target = base.joinpath(*parts)
    if target.is_symlink() or not target.is_file():
        raise FileNotFoundError(relative)
    real = target.resolve()
    if not real.is_relative_to(base):
        raise workspace.WorkspaceError("path escapes workspace")
    return real


def catalog(folder: str) -> dict:
    counts = {"total": 0, "document": 0, "image": 0, "model3d": 0, "web": 0, "code": 0}
    if not folder:
        return {"files": [], "counts": counts}
    try:
        base = workspace.folder(folder)
    except workspace.WorkspaceError:
        return {"files": [], "counts": counts}
    if not base.is_dir():
        return {"files": [], "counts": counts}
    items: list[dict] = []
    for path in base.rglob("*"):
        if len(items) >= MAX_FILES * 2:
            break
        if path.is_symlink() or not path.is_file():
            continue
        try:
            rel = path.relative_to(base)
        except ValueError:
            continue
        if any(part.startswith(".") or part in SKIP_DIRS for part in rel.parts):
            continue
        ext = path.suffix.lower()
        if ext in (".db", ".db-wal", ".db-shm", ".sqlite", ".sqlite3", ".pyc"):
            continue
        stat = path.stat()
        kind = kind_of(path)
        items.append({
            "path": rel.as_posix(),
            "name": path.name,
            "kind": kind,
            "ext": ext.lstrip("."),
            "size": int(stat.st_size),
            "mtime_ms": int(stat.st_mtime * 1000),
            "previewable": kind in ("document", "image", "web", "code", "model3d"),
        })
    items.sort(key=lambda item: (KIND_ORDER.get(item["kind"], 9), -item["mtime_ms"], item["path"]))
    trimmed = items[:MAX_FILES]
    for item in trimmed:
        counts["total"] += 1
        if item["kind"] in counts:
            counts[item["kind"]] += 1
    return {"files": trimmed, "counts": counts}


def read_preview(folder: str, relative: str) -> dict:
    target = resolve(folder, relative)
    stat = target.stat()
    kind = kind_of(target)
    ext = target.suffix.lower()
    payload = {
        "path": target.relative_to(workspace.folder(folder)).as_posix(),
        "name": target.name,
        "kind": kind,
        "ext": ext.lstrip("."),
        "size": int(stat.st_size),
        "mime": mime_for(target),
        "truncated": False,
        "text": None,
    }
    if ext not in (".png", ".jpg", ".jpeg", ".webp", ".gif", ".pdf", ".glb", ".stl"):
        raw = target.read_bytes()
        if len(raw) > MAX_PREVIEW_BYTES:
            payload["truncated"] = True
            raw = raw[:MAX_PREVIEW_BYTES]
        payload["text"] = raw.decode("utf-8", errors="replace")
    return payload
