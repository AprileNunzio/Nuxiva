import os
from dataclasses import dataclass

import psutil

GIB = 1024 ** 3


@dataclass(frozen=True)
class Signals:
    ram_gb: float
    cores: int
    vram_gb: float
    local_models: int
    cloud_ready: int
    brain_latency_ms: float | None
    stt_mode: str


def _vram_gb() -> float:
    from backend import resource_probe
    found = resource_probe._nvidia() or resource_probe._sysfs()
    return round((found or {}).get("gpu_mem_total", 0) / GIB, 1)


def _cloud_ready() -> int:
    from agenti.cloud.catalog import PROVIDERS
    from agenti.cloud.vault import vault
    return sum(1 for provider in PROVIDERS if vault.configured(provider.id))


def _latency(stats: dict) -> float | None:
    values = [float(s["avg_ms"]) for s in stats.values() if s.get("ok") and s.get("avg_ms")]
    return round(sum(values) / len(values), 1) if values else None


async def collect() -> Signals:
    from agenti.brain.brains import brains
    installed = [n for n in await brains.installed() if "embed" not in n]
    return Signals(
        ram_gb=round(psutil.virtual_memory().total / GIB, 1),
        cores=psutil.cpu_count() or 1,
        vram_gb=_vram_gb(),
        local_models=len(installed),
        cloud_ready=_cloud_ready(),
        brain_latency_ms=_latency(brains.stats),
        stt_mode=os.environ.get("NUXIVA_EAR_MODE", "offline").strip().lower(),
    )
