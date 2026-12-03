import re
import time

from config import env_get

CONTAINER = "nuxiva-voicestudio"
CHECK_EVERY = 60.0
_CPU = re.compile(r"^\s*(\d+(?:\.\d+)?)%\s*$")
state = {"in_flight": 0, "last": time.time(), "hot_since": 0.0, "checked": 0.0}


def begin() -> None:
    state["in_flight"] += 1
    state["last"] = time.time()


def end() -> None:
    state["in_flight"] = max(0, state["in_flight"] - 1)
    state["last"] = time.time()


def _number(key: str, default: float, lo: float, hi: float) -> float:
    try:
        return max(lo, min(hi, float(env_get(key, str(default)))))
    except ValueError:
        return default


def cpu_percent(text: str) -> float | None:
    match = _CPU.match(text or "")
    return float(match.group(1)) if match else None


def local_container() -> bool:
    return (env_get("NUXIVA_VOICESTUDIO", "0") == "1" and env_get("NUXIVA_VOICESTUDIO_CONTAINER", "0") == "1"
            and env_get("NUXIVA_VOICESTUDIO_WHERE", "local") != "remote")


async def tick(sh, report) -> bool:
    now = time.time()
    if now - state["checked"] < CHECK_EVERY:
        return False
    state["checked"] = now
    idle = _number("NUXIVA_VOICESTUDIO_IDLE_MIN", 8, 2, 120) * 60
    if not local_container() or state["in_flight"] or now - state["last"] < idle:
        state["hot_since"] = 0.0
        return False
    code, out = await sh("docker", "stats", "--no-stream", "--format", "{{.CPUPerc}}", CONTAINER, timeout=20)
    cpu = cpu_percent(out) if code == 0 else None
    if cpu is None or cpu < _number("NUXIVA_VOICESTUDIO_IDLE_CPU", 150, 50, 3200):
        state["hot_since"] = 0.0
        return False
    if not state["hot_since"]:
        state["hot_since"] = now
        return False
    if now - state["hot_since"] < idle:
        return False
    state["hot_since"] = 0.0
    report(int(cpu), int(idle // 60))
    await sh("docker", "restart", CONTAINER, timeout=120)
    return True
