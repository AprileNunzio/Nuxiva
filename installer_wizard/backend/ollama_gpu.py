import re

_LIBRARY = re.compile(r"\blibrary=([A-Za-z0-9_]+)")
_cache: dict = {}


def compute_libraries(log: str) -> set[str]:
    return {m.group(1).lower() for line in log.splitlines() if "inference compute" in line
            for m in [_LIBRARY.search(line)] if m}


def classify(libraries: set[str], gpu_listed: bool) -> str:
    if not libraries:
        return "unknown"
    if libraries - {"cpu"}:
        return "gpu"
    return "cpu_fallback" if gpu_listed else "cpu"


async def invocation(sh) -> str:
    code, out = await sh("systemctl", "show", "-p", "InvocationID", "--value", "ollama", timeout=5)
    value = out.strip() if code == 0 else ""
    return value if re.fullmatch(r"[0-9a-f]{32}", value) else ""


async def gpu_listed(sh) -> bool:
    code, out = await sh("nvidia-smi", "-L", timeout=10)
    return code == 0 and any(line.startswith("GPU ") for line in out.splitlines())


async def mode(sh) -> str:
    run_id = await invocation(sh)
    if not run_id:
        return "unknown"
    cached = _cache.get(run_id)
    if cached:
        return cached
    code, out = await sh("journalctl", "-u", "ollama", f"_SYSTEMD_INVOCATION_ID={run_id}",
                         "-o", "cat", "--no-pager", "-g", "inference compute", timeout=10)
    libraries = compute_libraries(out) if code == 0 else set()
    only_cpu = bool(libraries) and libraries <= {"cpu"}
    result = classify(libraries, only_cpu and await gpu_listed(sh))
    if result != "unknown":
        _cache.clear()
        _cache[run_id] = result
    return result
