import re

SAFE_PACKAGE = re.compile(r"^[a-z0-9][a-z0-9.+\-]{1,60}$")
ALLOWED_PREFIXES = ("nvidia-", "firmware-", "linux-headers-", "mesa-", "libgl1-mesa-", "xserver-xorg-video-")
NVIDIA_CANDIDATES = ("nvidia-driver", "nvidia-tesla-470-driver", "nvidia-legacy-390xx-driver", "nvidia-legacy-340xx-driver")
AMD_CANDIDATES = ("firmware-amd-graphics",)
KERNEL_NATIVE = {"8086": "i915 / xe"}


def allowed(package: str) -> bool:
    return bool(SAFE_PACKAGE.match(package)) and package.startswith(ALLOWED_PREFIXES)


def parse_candidate(policy: str) -> str:
    match = re.search(r"Candidate:\s*(\S+)", policy) or re.search(r"Candidato:\s*(\S+)", policy)
    value = match.group(1) if match else ""
    return "" if value in ("(none)", "(nessuno)") else value


def missing_components(sources: str) -> list[str]:
    needed = []
    for component in ("contrib", "non-free"):
        if not re.search(rf"(?m)^(deb|Components:).*(?<![\w-]){component}(?![\w-])", sources):
            needed.append(component)
    return needed


async def available(run, names: tuple[str, ...]) -> list[str]:
    found = []
    for name in names:
        code, out = await run("apt-cache", "policy", name)
        if code == 0 and parse_candidate(out) and allowed(name):
            found.append(name)
    return found


def _plan(status: str, gpu: dict, packages: list[str], notes: list[str], kernel: str = "") -> dict:
    steps = []
    if packages:
        steps = [["apt-get", "update"]]
        if kernel:
            steps.append(["apt-get", "install", "-y", f"linux-headers-{kernel}"])
        steps.append(["apt-get", "install", "-y", *packages])
    return {"status": status, "gpu": gpu.get("name", ""), "vendor_id": gpu.get("vendor_id", ""), "driver": gpu.get("driver", ""),
            "packages": packages, "steps": steps, "needs_reboot": bool(packages), "notes": notes}


async def make_plan(gpu: dict, run, sources: str, kernel: str, ask=None) -> dict:
    vendor = gpu.get("vendor_id", "")
    if vendor in KERNEL_NATIVE and gpu.get("state") == "driver_ready":
        return _plan("ready", gpu, [], [f"Driver nel kernel: {KERNEL_NATIVE[vendor]}"])
    if vendor == "10de":
        found = await available(run, NVIDIA_CANDIDATES)
        if not found:
            lacking = missing_components(sources)
            if lacking:
                notes = [f"I repository non includono {', '.join(lacking)}: senza non si vedono i driver NVIDIA proprietari. "
                         "Abilitarli è una modifica ai repository di sistema da approvare a parte, e le schede più vecchie restano comunque non supportate"]
                return _plan("needs_repository", gpu, [], notes)
            return _plan("unsupported", gpu, [], ["Nessun driver NVIDIA proprietario disponibile per questa distribuzione: resta il driver libero, adatto al solo display"])
        choice = found[0]
        if ask and len(found) > 1:
            picked = await ask(gpu, found)
            choice = picked if picked in found else choice
        return _plan("installable", gpu, [choice], [f"Pacchetto scelto: {choice}", "Dopo l'installazione serve un riavvio"], kernel)
    if vendor in ("1002", "1022"):
        found = await available(run, AMD_CANDIDATES)
        return _plan("installable" if found else "ready", gpu, found, ["Il driver amdgpu è nel kernel, mancano solo i firmware"] if found else [])
    return _plan("unknown", gpu, [], ["Produttore non riconosciuto: nessuna azione automatica"])


def validate(plan: dict) -> bool:
    return all(allowed(package) for package in plan.get("packages", []))
