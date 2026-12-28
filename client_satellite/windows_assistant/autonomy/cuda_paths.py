import os
import sys
from pathlib import Path

_registered = False


def _roots() -> list[Path]:
    roots = [Path(p) for p in sys.path if p]
    bundle = getattr(sys, "_MEIPASS", "")
    if bundle:
        roots.append(Path(bundle))
    return roots


def register() -> None:
    global _registered
    if _registered or os.name != "nt":
        return
    _registered = True
    for root in _roots():
        base = root / "nvidia"
        if not base.is_dir():
            continue
        for folder in base.glob("*/bin"):
            if folder.is_dir():
                os.add_dll_directory(str(folder))
                os.environ["PATH"] = str(folder) + os.pathsep + os.environ.get("PATH", "")
