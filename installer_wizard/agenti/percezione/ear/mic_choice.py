import os
import re
import subprocess

AUTO = "auto"
SAFE_NAME = re.compile(r"^[A-Za-z0-9_.:\-+@]{1,200}$")
MONITOR = re.compile(r"\.monitor$", re.I)
WEBCAM = re.compile(r"webcam|camera|c9\d\d", re.I)
EXTERNAL = re.compile(r"alsa_input\.usb|bluez_input", re.I)
INTERNAL = re.compile(r"alsa_input\.pci", re.I)


def parse(listing: str) -> list[str]:
    names = []
    for line in listing.splitlines():
        parts = line.split("\t")
        if len(parts) >= 2 and SAFE_NAME.match(parts[1]):
            names.append(parts[1])
    return names


def score(name: str) -> int:
    if MONITOR.search(name):
        return -1
    if WEBCAM.search(name):
        return 1
    if EXTERNAL.search(name):
        return 3
    if INTERNAL.search(name):
        return 2
    return 0


def best(names: list[str]) -> str | None:
    ranked = sorted((name for name in names if score(name) >= 0), key=lambda n: (-score(n), n))
    return ranked[0] if ranked else None


def choose(names: list[str], preferred: str) -> str | None:
    preferred = (preferred or AUTO).strip()
    if preferred != AUTO and preferred in names:
        return preferred
    return best(names)


def listing(prefix: list[str]) -> list[str]:
    try:
        out = subprocess.run([*prefix, "pactl", "list", "short", "sources"], capture_output=True, text=True,
                             timeout=4, check=False).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    return parse(out)


def source(prefix: list[str]) -> str | None:
    return choose(listing(prefix), os.environ.get("NUXIVA_EAR_MIC_SOURCE", AUTO))
