import logging
import os
import shutil
import subprocess

log = logging.getLogger("nuxiva.ear.device")
MIN_COMPUTE = 5.0
MIN_VRAM_MB = 1500
MODES = ("auto", "cpu", "gpu")


def _nvidia() -> tuple[float, int] | None:
    if not shutil.which("nvidia-smi"):
        return None
    try:
        out = subprocess.run(["nvidia-smi", "--query-gpu=compute_cap,memory.total", "--format=csv,noheader,nounits"],
                             capture_output=True, text=True, timeout=5, check=False).stdout
        cap, vram = [part.strip() for part in out.splitlines()[0].split(",")]
        return float(cap), int(float(vram))
    except (OSError, subprocess.SubprocessError, ValueError, IndexError) as exc:
        log.info("Scheda NVIDIA non leggibile: %s", exc)
        return None


def _cuda_ready() -> bool:
    try:
        import ctranslate2
        return ctranslate2.get_cuda_device_count() > 0
    except (ImportError, RuntimeError, OSError) as exc:
        log.info("CUDA non disponibile per il riconoscimento vocale: %s", exc)
        return False


def mode() -> str:
    value = os.environ.get("NUXIVA_STT_DEVICE", "auto").strip().lower()
    return value if value in MODES else "auto"


def gpu_usable() -> bool:
    found = _nvidia()
    return bool(found and found[0] >= MIN_COMPUTE and found[1] >= MIN_VRAM_MB and _cuda_ready())


def choose() -> tuple[str, str]:
    wanted = mode()
    if wanted == "cpu" or (wanted == "auto" and not gpu_usable()):
        return "cpu", "int8"
    if wanted == "gpu" and not gpu_usable():
        log.warning("GPU richiesta per la voce ma non utilizzabile: uso la CPU")
        return "cpu", "int8"
    return "cuda", "int8_float16"


def build(factory, name: str, threads: int, root: str):
    device, compute = choose()
    if device == "cuda":
        try:
            return factory(name, device=device, compute_type=compute, download_root=root)
        except (RuntimeError, ValueError, OSError) as exc:
            log.warning("Modello %s non caricato sulla GPU (%s): ripiego sulla CPU", name, exc)
    return factory(name, device="cpu", compute_type="int8", cpu_threads=threads, download_root=root)
