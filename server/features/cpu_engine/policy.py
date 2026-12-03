import json
from dataclasses import dataclass
from pathlib import Path

from server.features.cpu_engine.signals import Signals

OLLAMA = "ollama"
CPU_ENGINE = "cpu_engine"


@dataclass(frozen=True)
class Measurement:
    engine_tps: float
    baseline_tps: float


@dataclass(frozen=True)
class Decision:
    engine: str
    reason: str


def load_measurement(path: str) -> Measurement | None:
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
        engine = float(data["engine_tps"])
        baseline = float(data["baseline_tps"])
    except (OSError, ValueError, KeyError, TypeError):
        return None
    if engine <= 0 or baseline <= 0:
        return None
    return Measurement(engine, baseline)


def decide(signals: Signals, measurement: Measurement | None, installed: bool, mode: str,
           min_ram_mib: int, min_speedup: float) -> Decision:
    if mode == "off":
        return Decision(OLLAMA, "disabled")
    if not installed:
        return Decision(OLLAMA, "not_installed")
    if mode == "force":
        return Decision(CPU_ENGINE, "forced")
    if signals.gpu:
        return Decision(OLLAMA, "gpu")
    if signals.simd == "none":
        return Decision(OLLAMA, "no_simd")
    if signals.ram_mib < min_ram_mib:
        return Decision(OLLAMA, "low_memory")
    if measurement is not None:
        if measurement.engine_tps >= measurement.baseline_tps * min_speedup:
            return Decision(CPU_ENGINE, "measured_faster")
        return Decision(OLLAMA, "measured_slower")
    if signals.simd == "avx512":
        return Decision(CPU_ENGINE, "avx512_default")
    return Decision(OLLAMA, "unmeasured")
