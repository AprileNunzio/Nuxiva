from dataclasses import dataclass

from agenti.engines.contract import Manifest

PRIOR_SUCCESS = 0.7
LEARNED_SHARE = 0.4
ALPHA = 0.2


@dataclass(frozen=True)
class Environment:
    gpu_gb: float = 0.0
    cores: int = 1
    ram_gb: float = 1.0
    network: bool = False
    deadline_ms: float = 20_000.0


def blockers(manifest: Manifest, env: Environment) -> list[str]:
    reasons = []
    if manifest.needs_gpu_gb > env.gpu_gb:
        reasons.append("gpu")
    if manifest.needs_cores > env.cores:
        reasons.append("cores")
    if manifest.needs_ram_gb > env.ram_gb:
        reasons.append("ram")
    if manifest.needs_network and not env.network:
        reasons.append("network")
    return reasons


def rank_one(manifest: Manifest, env: Environment, success: float | None) -> float:
    if blockers(manifest, env):
        return 0.0
    speed = min(1.0, env.deadline_ms / manifest.latency_ms)
    learned = PRIOR_SUCCESS if success is None else success
    return round(manifest.fidelity * speed * ((1 - LEARNED_SHARE) + LEARNED_SHARE * learned), 4)


def update_success(previous: float | None, ok: bool) -> float:
    base = PRIOR_SUCCESS if previous is None else previous
    return round(base + ALPHA * ((1.0 if ok else 0.0) - base), 4)
