import asyncio
import json
import os
import resource
import shutil
import sys
import tempfile
from pathlib import Path

SPEC = Path(__file__).resolve().parent / "rasterizers.json"
TIMEOUT = 25
MAX_INPUT = 20 * 2 ** 20
MAX_OUTPUT = 24 * 2 ** 20


def specs() -> dict[str, dict]:
    raw = json.loads(SPEC.read_text(encoding="utf-8"))
    found = {}
    for suffix, item in raw.items():
        argv = item.get("argv")
        valid = (suffix.startswith(".") and isinstance(item.get("binary"), str) and "/" not in item["binary"]
                 and isinstance(argv, list) and all(isinstance(a, str) for a in argv) and item.get("out_ext") == ".png")
        if not valid:
            raise ValueError("raster_bad_spec")
        found[suffix] = item
    return found


def suffixes() -> frozenset[str]:
    return frozenset(specs())


def _limit() -> None:
    os.setsid()
    resource.setrlimit(resource.RLIMIT_CPU, (TIMEOUT, TIMEOUT))
    resource.setrlimit(resource.RLIMIT_FSIZE, (MAX_OUTPUT, MAX_OUTPUT))
    resource.setrlimit(resource.RLIMIT_NPROC, (64, 64))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


async def to_png(path: Path) -> bytes | None:
    spec = specs().get(path.suffix.lower())
    program = shutil.which(spec["binary"]) if spec else None
    isolate = shutil.which("unshare")
    if not spec or not program or not isolate or sys.platform != "linux":
        return None
    if path.is_symlink() or not path.is_file() or path.stat().st_size > MAX_INPUT:
        return None
    with tempfile.TemporaryDirectory(prefix="raster-") as tmp:
        work = Path(tmp)
        source = work / f"input{path.suffix.lower()}"
        await asyncio.to_thread(shutil.copyfile, path, source)
        target = work / "page"
        argv = [a.replace("{in}", str(source)).replace("{out}", str(target)) for a in spec["argv"]]
        process = await asyncio.create_subprocess_exec(
            isolate, "--net", "--", program, *argv, cwd=work, stdin=asyncio.subprocess.DEVNULL,
            stdout=asyncio.subprocess.DEVNULL, stderr=asyncio.subprocess.DEVNULL, preexec_fn=_limit,
            env={"PATH": "/usr/local/bin:/usr/bin:/bin", "HOME": str(work), "LANG": "C.UTF-8"})
        try:
            await asyncio.wait_for(process.wait(), TIMEOUT)
        except asyncio.TimeoutError:
            process.kill()
            await process.wait()
            return None
        produced = work / "page.png"
        if process.returncode != 0 or not produced.is_file() or produced.is_symlink() or produced.stat().st_size > MAX_OUTPUT:
            return None
        return await asyncio.to_thread(produced.read_bytes)
