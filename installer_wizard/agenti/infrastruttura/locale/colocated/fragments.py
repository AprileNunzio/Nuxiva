from pathlib import Path

MAX_FRAGMENTS = 64
Stamp = tuple[int, int]


def fragment_files(base: Path) -> tuple[Path, ...]:
    folder = base.with_suffix("")
    if folder.is_symlink() or not folder.is_dir():
        return ()
    found = tuple(sorted(p for p in folder.glob("*.json") if p.is_file() and not p.is_symlink()))
    return found[:MAX_FRAGMENTS + 1]


def stamp_of(path: Path) -> Stamp:
    info = path.stat()
    return info.st_mtime_ns, info.st_size


def stamps(base: Path, parts: tuple[Path, ...]) -> tuple[Stamp, ...]:
    return tuple(stamp_of(path) for path in (base, *parts))
