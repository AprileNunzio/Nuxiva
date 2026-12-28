import glob
import os
import re
import subprocess

PCI_ROOT = "/sys/bus/pci/devices"
ADDRESS = re.compile(r"^[0-9a-f]{4}:[0-9a-f]{2}:[0-9a-f]{2}\.[0-7]$")
NAME = re.compile(r'"[^"]*"\s+"([^"]*)"\s+"([^"]*)"')
VENDORS = {"10de": "NVIDIA", "1002": "AMD", "1022": "AMD", "8086": "Intel"}
GENERIC_DRIVERS = {"nouveau", "radeon", "vesa", "simplefb", "simpledrm", "bochs-drm", "virtio-pci"}
PROPRIETARY = {"10de": {"nvidia"}, "1002": {"amdgpu"}, "8086": {"i915", "xe"}}
DISPLAY_CLASS = re.compile(r"^0x03(00|02)[0-9a-f]{2}$")
HEX = re.compile(r"^0x[0-9a-f]{4}$")


def _read(path: str) -> str:
    try:
        with open(path, encoding="utf-8") as handle:
            return handle.read(64).strip().lower()
    except OSError:
        return ""


def _driver(device: str) -> str:
    try:
        return os.path.basename(os.readlink(os.path.join(device, "driver")))
    except OSError:
        return ""


def _label(device: str, fallback: str) -> str:
    address = os.path.basename(device)
    if not ADDRESS.match(address):
        return fallback
    try:
        out = subprocess.run(["lspci", "-s", address, "-mm"], capture_output=True, text=True, timeout=3, check=False).stdout
    except (OSError, subprocess.SubprocessError):
        return fallback
    found = NAME.search(out)
    if not found:
        return fallback
    model = re.search(r"\[([^\]]+)\]", found.group(2))
    return f"{found.group(1).split()[0]} {model.group(1) if model else found.group(2)}"[:120]


def _entry(device: str) -> dict | None:
    if not DISPLAY_CLASS.match(_read(os.path.join(device, "class"))):
        return None
    vendor = _read(os.path.join(device, "vendor"))
    code = _read(os.path.join(device, "device"))
    if not HEX.match(vendor) or not HEX.match(code):
        return None
    vendor_id, device_id, driver = vendor[2:], code[2:], _driver(device)
    if not driver:
        state = "driver_missing"
    elif driver in PROPRIETARY.get(vendor_id, set()):
        state = "driver_ready"
    elif driver in GENERIC_DRIVERS:
        state = "driver_missing"
    else:
        state = "driver_ready"
    return {"vendor": VENDORS.get(vendor_id, vendor_id), "vendor_id": vendor_id, "device_id": device_id,
            "driver": driver, "state": state, "name": _label(device, f"{VENDORS.get(vendor_id, vendor_id)} {vendor_id}:{device_id}")}


def pci_gpus() -> list[dict]:
    found = [_entry(device) for device in sorted(glob.glob(os.path.join(PCI_ROOT, "*")))]
    return [item for item in found if item]


def discrete_without_driver() -> dict | None:
    for item in pci_gpus():
        if item["vendor_id"] in ("10de", "1002") and item["state"] == "driver_missing":
            return item
    return None
