import asyncio
import os
import re
import resource
import secrets
import shutil
from pathlib import Path

from config import STATE_DIR, env_get

from agenti.software_hub import catalog, policy

MAX_INPUT = 1 << 20
MAX_FILE = 100 * 2 ** 20
MAX_FILES = 24
TAIL = 1200
OUT_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,60}")


def jobs_dir() -> Path:
    return Path(STATE_DIR) / "software" / "jobs"


def timeout() -> float:
    try:
        return float(max(10, min(900, int(env_get("NUXIVA_SOFTWARE_MAX_JOB_S", "300")))))
    except ValueError:
        return 300.0


def _limits() -> None:
    resource.setrlimit(resource.RLIMIT_FSIZE, (MAX_FILE, MAX_FILE))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def _arguments(app: dict, job: Path, outdir: Path, base: str) -> list[str]:
    values = {"{in}": str(job / f"input{app['drive']['input_ext']}"), "{out}": str(outdir / f"result{app['drive']['output_ext']}"),
              "{outdir}": str(outdir), "{inbase}": str(job / base)}
    out = []
    for arg in app["drive"]["args"]:
        for key, value in values.items():
            arg = arg.replace(key, value)
        out.append(arg)
    return out


def _environment(app: dict, job: Path, outdir: Path) -> dict:
    env = {"PATH": "/usr/local/bin:/usr/bin:/bin", "HOME": str(job), "LANG": "C.UTF-8", "TMPDIR": str(job), "DISPLAY": ""}
    for key, template in app["drive"].get("env", {}).items():
        if re.fullmatch(r"NUXIVA_[A-Z_]{1,20}", key):
            env[key] = template.replace("{out}", str(outdir / f"result{app['drive']['output_ext']}"))
    return env


def _collect(outdir: Path, job: Path) -> list[dict]:
    files = []
    for path in sorted(list(outdir.iterdir()) + [p for p in job.iterdir() if p.suffix in (".frd", ".dat")])[:MAX_FILES]:
        if path.is_file() and not path.is_symlink() and path.stat().st_size <= MAX_FILE and OUT_NAME.fullmatch(path.name):
            files.append({"name": path.name, "bytes": path.stat().st_size, "path": str(path)})
    return files


TICK = 2.0


async def _watch(process, outdir: Path, job: Path, on_progress) -> bytes:
    task = asyncio.ensure_future(process.communicate())
    seen: set[tuple] = set()
    try:
        while True:
            done, _ = await asyncio.wait({task}, timeout=TICK)
            if on_progress is not None:
                files = _collect(outdir, job)
                stamp = {(f["name"], f["bytes"]) for f in files}
                if stamp and stamp != seen:
                    seen = stamp
                    await on_progress(files)
            if done:
                return task.result()[0]
    finally:
        if not task.done():
            task.cancel()


async def run(app_id: str, content: str, on_progress=None) -> dict:
    app = catalog.get(app_id)
    if not policy.open_license(app["license"]):
        return {"status": "blocked", "reason": "license_not_open"}
    if "drive" not in app:
        return {"status": "not_scriptable", "app": app["id"], "guide": app.get("guide", "")}
    binary = shutil.which(app["binary"])
    if binary is None:
        return {"status": "not_installed", "app": app["id"]}
    if app.get("source") == "discovered" and not policy.provided_by(binary, app["install"]["package"]):
        return {"status": "blocked", "reason": "binary_not_from_package"}
    data = str(content).encode("utf-8")
    if not data or len(data) > MAX_INPUT:
        raise ValueError("input_size")
    job = jobs_dir() / f"{app['id']}-{secrets.token_hex(6)}"
    outdir = job / "out"
    outdir.mkdir(parents=True, mode=0o700)
    job.chmod(0o700)
    source = job / f"input{app['drive']['input_ext']}"
    source.write_bytes(data)
    base = source.stem
    command = [binary, *_arguments(app, job, outdir, base)]
    if app["drive"].get("needs_display") and shutil.which("xvfb-run"):
        command = ["xvfb-run", "-a", *command]
    process = await asyncio.create_subprocess_exec(*command, cwd=job, env=_environment(app, job, outdir), stdin=asyncio.subprocess.DEVNULL,
                                                   stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT, preexec_fn=_limits, start_new_session=True)
    try:
        out = await asyncio.wait_for(_watch(process, outdir, job, on_progress), timeout())
    except TimeoutError:
        try:
            os.killpg(process.pid, 9)
        except ProcessLookupError:
            process.kill()
        await process.wait()
        return {"status": "timeout", "job": job.name, "files": _collect(outdir, job)}
    return {"status": "ok" if process.returncode == 0 else "failed", "exit_code": process.returncode, "job": job.name,
            "log_tail": out.decode("utf-8", "replace")[-TAIL:], "files": _collect(outdir, job)}
