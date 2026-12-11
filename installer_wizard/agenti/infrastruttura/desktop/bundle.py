from pathlib import Path

ENTRY = "widget.js"
PARTS_DIR = "parts"
MAX_PARTS = 16
MAX_BYTES = 2 * 1024 * 1024


class BundleError(ValueError):
    pass


def parts(folder: Path) -> list[Path]:
    base = folder / PARTS_DIR
    if base.is_symlink() or not base.is_dir():
        return []
    found = sorted(p for p in base.glob("*.js") if p.is_file() and not p.is_symlink())
    if len(found) > MAX_PARTS:
        raise BundleError(f"troppi file in {PARTS_DIR}")
    return found


def sources(folder: Path) -> list[Path]:
    entry = folder / ENTRY
    return [*parts(folder), entry] if entry.is_file() else []


def script(folder: Path) -> bytes | None:
    files = sources(folder)
    if not files:
        return None
    chunks = [path.read_bytes() for path in files]
    if sum(len(c) for c in chunks) > MAX_BYTES:
        raise BundleError("widget troppo grande")
    if len(files) == 1:
        return chunks[0]
    return b"(() => {\n" + b"\n".join(chunks) + b"\n})();\n"


def text(folder: Path) -> str:
    raw = script(folder)
    return raw.decode("utf-8") if raw is not None else ""


def latest_mtime(folder: Path) -> float:
    stamps = [p.stat().st_mtime for p in folder.glob("widget.*")]
    stamps += [p.stat().st_mtime for p in parts(folder)]
    return max(stamps)
