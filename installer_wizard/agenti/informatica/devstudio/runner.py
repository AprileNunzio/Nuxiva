import asyncio
import os
import shutil
import sys
from pathlib import Path

from agenti.devstudio import toolchains
from agenti.devstudio.workspace import DevError, safe_path

try:
    import resource
except ImportError:
    resource = None

TIMEOUT = 60
OUTPUT_LIMIT = 20000
LIMITS = ((resource.RLIMIT_CPU, 60), (resource.RLIMIT_FSIZE, 20 * 1024 * 1024), (resource.RLIMIT_NOFILE, 256), (resource.RLIMIT_NPROC, 128)) if resource else ()
ISOLATION_MISSING = "isolamento di rete non disponibile (manca unshare): non eseguo codice scritto da un agente"


def names() -> list[str]:
    return list(toolchains.load())


def _limit() -> None:
    if resource is None:
        raise DevError(ISOLATION_MISSING)
    os.setsid()
    for kind, value in LIMITS:
        resource.setrlimit(kind, (value, value))


def _steps(spec: dict, folder: Path, entry: str) -> list[list[str]]:
    argv = list(spec["argv"])
    if spec["entry"]:
        target = safe_path(folder, entry)
        if target.suffix != spec["entry"] or not target.is_file():
            raise DevError(f"serve un file {spec['entry']} esistente nel progetto")
        argv = [target.relative_to(folder).as_posix() if a == "{entry}" else a for a in argv]
    if spec["needs_file"] and not (folder / spec["needs_file"]).is_file():
        raise DevError(f"manca {spec['needs_file']} nel progetto")
    program = shutil.which(spec["binary"])
    if not program:
        raise DevError(f"{spec['binary']} non è installato sul server")
    steps = [[program, *argv]]
    steps.extend([str(folder / item)] for item in spec["then"])
    return steps


def command(check: str, folder: Path, entry: str) -> list[str]:
    spec = toolchains.load().get(check)
    if spec is None:
        raise DevError(f"controllo sconosciuto: {', '.join(names())}")
    return _steps(spec, folder, entry)[0]


def environment(folder: Path, spec: dict | None = None) -> dict:
    env = {"PATH": "/usr/local/bin:/usr/bin:/bin", "HOME": str(folder), "LANG": "C.UTF-8", "PYTHONDONTWRITEBYTECODE": "1",
           "PYTHONIOENCODING": "utf-8"}
    if spec is None:
        return env
    program = shutil.which(spec["binary"])
    if program and str(Path(program).parent) not in env["PATH"].split(":"):
        env["PATH"] = f"{Path(program).parent}:{env['PATH']}"
    for key in spec["env_host"]:
        if os.environ.get(key):
            env[key] = os.environ[key]
    for key, value in spec["env"].items():
        env[key] = str(folder / value) if value.startswith(("target", "cache")) else value
    return env


async def _execute(argv: list[str], folder: Path, env: dict) -> tuple[int, str]:
    process = await asyncio.create_subprocess_exec(
        shutil.which("unshare"), "--net", "--", *argv, cwd=folder, env=env, stdin=asyncio.subprocess.DEVNULL,
        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT, preexec_fn=_limit)
    try:
        data, _ = await asyncio.wait_for(process.communicate(), TIMEOUT)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
        return 124, f"interrotto dopo {TIMEOUT} secondi"
    return process.returncode or 0, data.decode("utf-8", errors="replace")


async def run(check: str, folder: Path, entry: str = "") -> tuple[int, str]:
    spec = toolchains.load().get(check)
    if spec is None:
        raise DevError(f"controllo sconosciuto: {', '.join(names())}")
    if resource is None or sys.platform != "linux" or not shutil.which("unshare"):
        raise DevError(ISOLATION_MISSING)
    steps = _steps(spec, folder, entry)
    for item in spec["prepare"]:
        (folder / item).mkdir(parents=True, exist_ok=True)
    env = environment(folder, spec)
    output = ""
    code = 0
    for argv in steps:
        code, text = await _execute(argv, folder, env)
        output += text
        if code != 0:
            break
    return code, output[-OUTPUT_LIMIT:]
