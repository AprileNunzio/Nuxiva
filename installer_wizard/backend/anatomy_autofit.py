from __future__ import annotations

import glob
import os
import platform
from pathlib import Path
from typing import Any

from anatomy_scanner import AnatomyScanner, scanner as default_scanner


def _detect_ram_mb() -> int:
    try:
        for line in Path("/proc/meminfo").read_text(encoding="utf-8").splitlines():
            if line.startswith("MemTotal:"):
                kb = int(line.split()[1])
                return max(256, kb // 1024)
    except Exception:
        pass
    try:
        import psutil
        return int(psutil.virtual_memory().total // (1024 * 1024))
    except Exception:
        return 4096


def _platform_tag() -> str:
    sys_name = platform.system().lower()
    machine = platform.machine().lower()
    arch = "arm64" if machine in ("aarch64", "arm64") else ("x86_64" if machine in ("x86_64", "amd64") else machine)
    return f"{sys_name}-{arch}"


def probe_hardware() -> dict[str, Any]:
    """Detect host CPU architecture, cores, RAM, GPU, and attached media sensors."""
    ram_mb = _detect_ram_mb()
    has_nvidia = bool(glob.glob("/dev/nvidia[0-9]*"))
    has_drm = bool(glob.glob("/dev/dri/renderD*"))
    has_gpu = has_nvidia or has_drm
    cameras = len(glob.glob("/dev/video*"))

    return {
        "platform": _platform_tag(),
        "cpu_cores": os.cpu_count() or 1,
        "ram_mb": ram_mb,
        "ram_gb": round(ram_mb / 1024.0, 1),
        "has_gpu": has_gpu,
        "gpu_vendor": "nvidia" if has_nvidia else ("drm" if has_drm else "none"),
        "cameras_detected": cameras,
    }


def check_algorithm_fit(algo: dict[str, Any], hw: dict[str, Any]) -> dict[str, Any]:
    """Evaluate whether an algorithm fits the current robot/PC hardware."""
    reqs = algo.get("requirements") or {}
    ram_req = int(reqs.get("ram_mb") or 0)
    gpu_req = str(reqs.get("gpu") or "none").lower()
    platforms = list(reqs.get("platforms") or [])

    if platforms and hw["platform"] not in platforms:
        return {"compatible": False, "reason": f"unsupported_platform:{hw['platform']}"}
    if gpu_req == "required" and not hw["has_gpu"]:
        return {"compatible": False, "reason": "gpu_required"}
    if ram_req > 0 and ram_req > int(hw["ram_mb"] * 0.65):
        return {"compatible": False, "reason": f"insufficient_ram:{ram_req}MB"}

    return {"compatible": True, "reason": "ok"}


def recommend_profile(hw: dict[str, Any] | None = None) -> str:
    info = hw or probe_hardware()
    if info["ram_mb"] <= 4096:
        return "low_power"
    if info["has_gpu"] and info["ram_mb"] >= 12288:
        return "max_quality"
    return "default"


def hardware_report(scanner: AnatomyScanner | None = None, hw: dict[str, Any] | None = None) -> dict[str, Any]:
    sc = scanner or default_scanner
    info = hw or probe_hardware()
    snap = sc.scan()
    compatibility: dict[str, dict[str, Any]] = {}
    for slot in snap["slots"]:
        for algo in slot["algorithms"]:
            compatibility[f"{slot['slot']}:{algo['id']}"] = check_algorithm_fit(algo, info)
    return {
        "hardware": info,
        "recommended_profile": recommend_profile(info),
        "compatibility": compatibility,
    }


def apply_autofit(
    scanner: AnatomyScanner | None = None,
    *,
    clear_overrides: bool = False,
    hw: dict[str, Any] | None = None,
) -> dict[str, Any]:
    sc = scanner or default_scanner
    info = hw or probe_hardware()
    rec = recommend_profile(info)
    snap = sc.set_profile(rec, clear_overrides=clear_overrides)
    return {
        "hardware": info,
        "applied_profile": rec,
        "snapshot": snap,
    }
