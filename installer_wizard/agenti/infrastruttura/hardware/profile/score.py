from dataclasses import dataclass

from config import env_get

from agenti.hardware.profile.signals import Signals

WEIGHTS = {"ram": 0.4, "cores": 0.3, "gpu": 0.3}
REFERENCE = {"ram": 16.0, "cores": 8.0, "gpu": 8.0}
FULL_AT = 0.55
LOCAL_BRAIN_AT = 0.7
LOCAL_STT_AT = 0.4
SLOW_BRAIN_MS = 4000.0


@dataclass(frozen=True)
class Recommendation:
    capacity: float
    profile: str
    brain: str
    stt: str
    reasons: tuple[str, ...]

    def to_dict(self) -> dict:
        return {"capacity": self.capacity, "profile": self.profile, "brain": self.brain, "stt": self.stt,
                "reasons": list(self.reasons)}


def _threshold(name: str, default: float) -> float:
    try:
        return min(1.0, max(0.0, float(env_get(name, str(default)))))
    except ValueError:
        return default


def capacity(signals: Signals) -> float:
    parts = {
        "ram": signals.ram_gb / REFERENCE["ram"],
        "cores": signals.cores / REFERENCE["cores"],
        "gpu": signals.vram_gb / REFERENCE["gpu"],
    }
    return round(sum(WEIGHTS[k] * min(1.0, v) for k, v in parts.items()), 3)


def recommend(signals: Signals) -> Recommendation:
    power = capacity(signals)
    reasons: list[str] = []
    reach = signals.cloud_ready > 0 or signals.local_models > 0
    reasons.append("capacity_high" if power >= _threshold("NUXIVA_PROFILE_FULL_AT", FULL_AT) else "capacity_low")
    if signals.vram_gb <= 0:
        reasons.append("no_gpu")
    if not reach:
        reasons.append("no_brain")
    elif signals.cloud_ready:
        reasons.append("cloud_brain")
    if signals.local_models:
        reasons.append("local_brain")
    if signals.brain_latency_ms is not None and signals.brain_latency_ms > SLOW_BRAIN_MS:
        reasons.append("slow_brain")
    profile = "full" if reach and power >= _threshold("NUXIVA_PROFILE_FULL_AT", FULL_AT) else "light"
    local_ok = power >= _threshold("NUXIVA_PROFILE_LOCAL_BRAIN_AT", LOCAL_BRAIN_AT) and signals.local_models > 0
    if local_ok and not (signals.cloud_ready and signals.brain_latency_ms is not None and signals.brain_latency_ms > SLOW_BRAIN_MS):
        brain = "local"
    elif signals.cloud_ready:
        brain = "cloud"
    elif signals.local_models:
        brain = "local_small"
    else:
        brain = "none"
    if power >= _threshold("NUXIVA_PROFILE_LOCAL_STT_AT", LOCAL_STT_AT):
        stt = "local"
    elif signals.cloud_ready:
        stt = "online"
    else:
        stt = "local_small"
    return Recommendation(capacity=power, profile=profile, brain=brain, stt=stt, reasons=tuple(reasons))
