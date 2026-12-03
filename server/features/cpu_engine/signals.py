import os
from dataclasses import dataclass
from pathlib import Path

_AVX512_REQUIRED = {"avx512f", "avx512bw", "avx512vl", "avx512_vnni", "avx512_vbmi"}
_AVX2_REQUIRED = {"avx2", "fma", "bmi2"}


@dataclass(frozen=True)
class Signals:
    gpu: bool
    simd: str
    ram_mib: int
    cores: int


def simd_tier(flags: set[str]) -> str:
    if _AVX512_REQUIRED <= flags:
        return "avx512"
    if _AVX2_REQUIRED <= flags:
        return "avx2"
    return "none"


def read_flags(cpuinfo: str) -> set[str]:
    for line in cpuinfo.splitlines():
        if line.startswith("flags"):
            _, _, rest = line.partition(":")
            return set(rest.split())
    return set()


def read_ram_mib(meminfo: str) -> int:
    for line in meminfo.splitlines():
        if line.startswith("MemTotal:"):
            return int(line.split()[1]) // 1024
    return 0


def has_gpu(root: str = "/proc/driver/nvidia/gpus") -> bool:
    path = Path(root)
    return path.is_dir() and any(path.iterdir())


def read_text(path: str) -> str:
    try:
        return Path(path).read_text(encoding="utf-8", errors="ignore")
    except OSError:
        return ""


def collect() -> Signals:
    return Signals(
        gpu=has_gpu(),
        simd=simd_tier(read_flags(read_text("/proc/cpuinfo"))),
        ram_mib=read_ram_mib(read_text("/proc/meminfo")),
        cores=os.cpu_count() or 1,
    )
