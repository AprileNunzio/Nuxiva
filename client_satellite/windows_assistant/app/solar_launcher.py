import logging
import subprocess
from pathlib import Path

from settings import paths

log = logging.getLogger("nuxiva.solar")
SOLAR_RELATIVE = Path("Solar") / "nuxiva-solar.exe"


def executable() -> Path:
    return paths.APP_DIR / SOLAR_RELATIVE


def available() -> bool:
    return executable().is_file()


def launch() -> bool:
    target = executable()
    if not target.is_file():
        return False
    try:
        subprocess.Popen([str(target)], cwd=str(target.parent), close_fds=True)
    except OSError as exc:
        log.error("Nuxiva Solar non avviato: %s", exc)
        return False
    return True
