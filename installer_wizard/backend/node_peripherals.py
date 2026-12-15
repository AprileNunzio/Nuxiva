from __future__ import annotations

import glob
import os
from pathlib import Path
from typing import Any

from mesh_provisioner import MeshStateLedger, mesh_ledger
from node_hardware import get_node_hardware

# Well-known USB Vendor:Product IDs for Zigbee coordinators & Bluetooth dongles.
ZIGBEE_VIDS = {
    "10c4": "Silicon Labs (Sonoff / Zigbee)",
    "1cf1": "Dresden Elektronik (ConBee / RaspBee)",
    "0451": "Texas Instruments (CC2652 / Zigbee)",
    "1a86": "QinHeng (CH340 Zigbee / Serial)",
}

BLUETOOTH_CLASSES = {"e0"}  # USB Wireless Controller (Bluetooth)

ALWAYS_NODE_MODULES = ("connections", "task_manager", "client_link")

PERIPHERAL_SCHEMAS: dict[str, list[dict[str, Any]]] = {
    "usb_bluetooth": [
        {"key": "enabled", "type": "boolean", "label_it": "Attivo", "label_en": "Enabled", "default": True},
        {"key": "discoverable", "type": "boolean", "label_it": "Visibile", "label_en": "Discoverable", "default": False},
        {"key": "alias", "type": "string", "label_it": "Nome Bluetooth", "label_en": "Bluetooth Alias", "default": "Nuxiva-Node"},
    ],
    "usb_zigbee": [
        {"key": "enabled", "type": "boolean", "label_it": "Coordinatore attivo", "label_en": "Coordinator enabled", "default": True},
        {"key": "channel", "type": "number", "label_it": "Canale Zigbee (11-26)", "label_en": "Zigbee Channel (11-26)", "default": 15, "min": 11, "max": 26},
        {"key": "pan_id", "type": "string", "label_it": "PAN ID", "label_en": "PAN ID", "default": "0x1a62"},
        {"key": "permit_join", "type": "boolean", "label_it": "Consenti associazione nuovi dispositivi", "label_en": "Permit join", "default": False},
    ],
    "usb_camera": [
        {"key": "enabled", "type": "boolean", "label_it": "Attiva", "label_en": "Enabled", "default": True},
        {"key": "resolution", "type": "string", "label_it": "Risoluzione", "label_en": "Resolution", "default": "1280x720"},
        {"key": "fps", "type": "number", "label_it": "FPS", "label_en": "FPS", "default": 30, "min": 5, "max": 60},
    ],
    "usb_audio": [
        {"key": "enabled", "type": "boolean", "label_it": "Attivo", "label_en": "Enabled", "default": True},
        {"key": "volume", "type": "number", "label_it": "Volume (%)", "label_en": "Volume (%)", "default": 80, "min": 0, "max": 100},
    ],
    "usb_printer": [
        {"key": "enabled", "type": "boolean", "label_it": "Attiva", "label_en": "Enabled", "default": True},
        {"key": "shared_on_mesh", "type": "boolean", "label_it": "Condividi sulla rete mesh", "label_en": "Share on mesh", "default": True},
    ],
    "display": [
        {"key": "enabled", "type": "boolean", "label_it": "Kiosk attivo", "label_en": "Kiosk enabled", "default": True},
        {"key": "brightness", "type": "number", "label_it": "Luminosità (%)", "label_en": "Brightness (%)", "default": 80, "min": 10, "max": 100},
    ],
}


def _read_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8", errors="ignore").strip()
    except OSError:
        return ""


def probe_usb_devices(sys_usb_root: Path | None = None) -> list[dict[str, Any]]:
    """Inspect /sys/bus/usb/devices for USB Zigbee coordinators, Bluetooth dongles, etc."""
    root = sys_usb_root or Path("/sys/bus/usb/devices")
    if not root.is_dir():
        return []
    found: list[dict[str, Any]] = []
    for dev in sorted(root.iterdir()):
        vid = _read_text(dev / "idVendor").lower()
        pid = _read_text(dev / "idProduct").lower()
        if not vid or not pid:
            continue
        product = _read_text(dev / "product") or f"USB {vid}:{pid}"
        manufacturer = _read_text(dev / "manufacturer")
        dev_class = _read_text(dev / "bDeviceClass").lower()
        low = f"{product} {manufacturer}".lower()

        kind = ""
        if "zigbee" in low or "conbee" in low or "sonoff" in low or vid in ZIGBEE_VIDS:
            kind = "usb_zigbee"
        elif "bluetooth" in low or dev_class in BLUETOOTH_CLASSES:
            kind = "usb_bluetooth"

        if kind:
            found.append({
                "id": f"{kind}_{vid}_{pid}",
                "kind": kind,
                "name": product,
                "vendor": manufacturer or ZIGBEE_VIDS.get(vid, vid),
                "usb_id": f"{vid}:{pid}",
                "device_path": str(dev),
            })
    return found


def get_saved_peripheral_configs(node_id: str, *, ledger: MeshStateLedger | None = None) -> dict[str, dict[str, Any]]:
    active_ledger = ledger or mesh_ledger
    configs: dict[str, dict[str, Any]] = {}
    for blk in active_ledger.read_blocks():
        if blk.get("section") != "mesh.peripherals" or blk.get("action") != "SET_PERIPHERAL_CONFIG":
            continue
        payload = blk.get("payload") or {}
        if payload.get("node_id") == node_id and payload.get("peripheral_id"):
            configs[str(payload["peripheral_id"])] = dict(payload.get("values") or {})
    return configs


def save_peripheral_config(
    node_id: str,
    peripheral_id: str,
    kind: str,
    values: dict[str, Any],
    *,
    operator: str = "admin",
    ledger: MeshStateLedger | None = None,
) -> dict[str, Any]:
    active_ledger = ledger or mesh_ledger
    schema = PERIPHERAL_SCHEMAS.get(kind, [])
    allowed_keys = {f["key"] for f in schema}
    cleaned = {k: v for k, v in values.items() if not allowed_keys or k in allowed_keys}
    payload = {
        "node_id": node_id,
        "peripheral_id": peripheral_id,
        "kind": kind,
        "values": cleaned,
        "operator": operator,
    }
    block = active_ledger.append_state_change("mesh.peripherals", "SET_PERIPHERAL_CONFIG", payload)
    return {"block": block, "config": cleaned}


def scan_node_peripherals(
    node_id: str,
    *,
    sys_root: Path | None = None,
    dev_root: Path | None = None,
    ledger: MeshStateLedger | None = None,
) -> dict[str, Any]:
    """Auto-detect connected peripherals on a node and compute the exact visible node modules."""
    sys_base = sys_root or Path("/sys")
    dev_base = dev_root or Path("/dev")
    saved = get_saved_peripheral_configs(node_id, ledger=ledger)
    hw_cfg = get_node_hardware(node_id, ledger=ledger)

    peripherals: list[dict[str, Any]] = []
    seen_ids: set[str] = set()

    def _add(item: dict[str, Any]) -> None:
        pid = item["id"]
        if pid in seen_ids:
            return
        seen_ids.add(pid)
        schema = PERIPHERAL_SCHEMAS.get(item["kind"], [])
        defaults = {f["key"]: f["default"] for f in schema}
        item["schema"] = schema
        item["config"] = {**defaults, **saved.get(pid, {})}
        peripherals.append(item)

    # 1. USB Zigbee & USB Bluetooth from sysfs
    for usb in probe_usb_devices(sys_base / "bus" / "usb" / "devices"):
        _add(usb)

    # 2. Bluetooth HCI adapters (/sys/class/bluetooth/hci*)
    bt_adapters = sorted(glob.glob(str(sys_base / "class" / "bluetooth" / "hci*")))
    for hci in bt_adapters:
        name = Path(hci).name
        _add({"id": f"bt_{name}", "kind": "usb_bluetooth", "name": f"Bluetooth ({name})", "vendor": "HCI", "device_path": hci})

    # 3. Connected Displays (/sys/class/drm/card*-*/status == connected)
    displays = []
    for status_file in sorted(glob.glob(str(sys_base / "class" / "drm" / "card*-*" / "status"))):
        if _read_text(Path(status_file)) == "connected":
            conn = Path(status_file).parent.name
            displays.append(conn)
            _add({"id": f"display_{conn}", "kind": "display", "name": f"Display ({conn})", "vendor": "DRM", "device_path": conn})

    # 4. Cameras (/dev/video*)
    cameras = sorted(glob.glob(str(dev_base / "video*")))
    if cameras:
        _add({"id": "usb_camera_0", "kind": "usb_camera", "name": f"Camera ({Path(cameras[0]).name})", "vendor": "V4L2", "device_path": cameras[0]})

    # 5. Audio capture (mic) & playback (/dev/snd/pcm*c, pcm*p)
    mics = sorted(glob.glob(str(dev_base / "snd" / "pcm*c")))
    speakers = sorted(glob.glob(str(dev_base / "snd" / "pcm*p")))
    if speakers:
        _add({"id": "audio_out_0", "kind": "usb_audio", "name": "Audio Output", "vendor": "ALSA", "device_path": speakers[0]})

    # 6. USB Printers (/dev/usb/lp*)
    printers = sorted(glob.glob(str(dev_base / "usb" / "lp*")))
    for pr in printers:
        name = Path(pr).name
        _add({"id": f"printer_{name}", "kind": "usb_printer", "name": f"USB Printer ({name})", "vendor": "USB", "device_path": pr})

    # 7. Configured hardware links (e.g. Comau e.DO on Ethernet or USB camera)
    for link in hw_cfg.get("links") or []:
        proto = str(link.get("protocol", ""))
        if proto == "usb_camera":
            _add({"id": f"link_{link['interface']}", "kind": "usb_camera", "name": link.get("label") or "USB Camera", "vendor": "Configured", "device_path": link.get("target", "")})

    kinds = {p["kind"] for p in peripherals}
    emb_id = str(hw_cfg.get("embodiment_id") or os.environ.get("NUXIVA_EMBODIMENT", "pc_linux"))
    is_brain = emb_id in ("pc_brain", "pc_linux", "")

    present_modules: list[str] = list(ALWAYS_NODE_MODULES)
    if is_brain:
        present_modules.append("brain")
    if "usb_bluetooth" in kinds:
        present_modules.append("bluetooth")
    if "usb_camera" in kinds:
        present_modules.append("camera")
    if "display" in kinds:
        present_modules.extend(["display", "whiteboard"])
    if speakers:
        present_modules.append("audio")
    if mics:
        present_modules.append("mic")
    if "usb_printer" in kinds:
        present_modules.append("printers")

    return {
        "node_id": node_id,
        "embodiment_id": emb_id,
        "present_modules": present_modules,
        "peripherals": peripherals,
        "capabilities": {
            "has_display": "display" in kinds,
            "has_bluetooth": "usb_bluetooth" in kinds,
            "has_zigbee": "usb_zigbee" in kinds,
            "has_camera": "usb_camera" in kinds,
            "has_audio": bool(speakers),
            "has_mic": bool(mics),
            "has_printer": "usb_printer" in kinds,
        },
    }
