from __future__ import annotations

import ipaddress
import re
from typing import Any

from mesh_provisioner import MeshStateLedger, mesh_ledger

BOARD_RULES: dict[str, dict[str, set[int]]] = {
    "esp32": {
        "reserved": {6, 7, 8, 9, 10, 11},  # Internal SPI flash pins
        "input_only": {34, 35, 36, 39},
        "valid": set(range(0, 40)) - {20, 24, 28, 29, 30, 31, 37, 38},
    },
    "esp32_s3": {
        "reserved": {26, 27, 28, 29, 30, 31, 32},
        "input_only": set(),
        "valid": set(range(0, 49)),
    },
    "raspberry_pi": {
        "reserved": set(),
        "input_only": set(),
        "valid": set(range(2, 28)),
    },
}

ALLOWED_BUSES = {"gpio_in", "gpio_in_pullup", "gpio_out", "pwm", "i2s", "i2c", "spi", "uart", "adc"}
OUTPUT_BUSES = {"gpio_out", "pwm"}
ALLOWED_LINK_PROTOCOLS = {"rosbridge_ws", "can", "serial", "modbus", "onvif", "usb_camera", "wifi_mesh", "ethernet_raw"}
IFACE_RE = re.compile(r"^[a-z0-9][a-z0-9_.:-]{0,31}$")


class HardwareConfigError(ValueError):
    """Raised when a node's physical hardware, Ethernet link, or GPIO pinout is unsafe or invalid."""


def validate_pinout(board: str, pinout: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Validate GPIO/I2S/I2C/PWM pin assignments against board electrical safety rules."""
    board_key = str(board or "esp32").strip().lower()
    rules = BOARD_RULES.get(board_key)
    if rules is None:
        raise HardwareConfigError(f"unsupported_board:{board_key}")

    seen_pins: set[int] = set()
    cleaned: list[dict[str, Any]] = []
    for raw in pinout:
        if not isinstance(raw, dict):
            raise HardwareConfigError("invalid_pin_entry")
        try:
            pin = int(raw["pin"])
        except (KeyError, TypeError, ValueError) as exc:
            raise HardwareConfigError("invalid_pin_number") from exc

        bus = str(raw.get("bus", "gpio_in")).strip().lower()
        role = str(raw.get("role", "")).strip()
        label = str(raw.get("label", "")).strip()[:80]

        if pin in rules["reserved"]:
            raise HardwareConfigError(f"reserved_flash_pin:{board_key}:gpio{pin}")
        if pin not in rules["valid"]:
            raise HardwareConfigError(f"invalid_gpio_for_board:{board_key}:gpio{pin}")
        if pin in seen_pins:
            raise HardwareConfigError(f"duplicate_pin_assignment:gpio{pin}")
        if bus not in ALLOWED_BUSES:
            raise HardwareConfigError(f"unsupported_bus:{bus}")
        if bus in OUTPUT_BUSES and pin in rules["input_only"]:
            raise HardwareConfigError(f"input_only_pin_cannot_output:{board_key}:gpio{pin}")
        if not role:
            raise HardwareConfigError(f"missing_pin_role:gpio{pin}")

        seen_pins.add(pin)
        cleaned.append({"pin": pin, "bus": bus, "role": role, "label": label or role})
    return cleaned


def validate_links(links: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Validate Ethernet, USB, serial, or CAN peripheral links attached to a node."""
    cleaned: list[dict[str, Any]] = []
    for raw in links:
        if not isinstance(raw, dict):
            raise HardwareConfigError("invalid_link_entry")
        iface = str(raw.get("interface", "")).strip()
        protocol = str(raw.get("protocol", "")).strip().lower()
        target = str(raw.get("target", "")).strip()
        label = str(raw.get("label", "")).strip()[:80]
        ip_cidr = str(raw.get("ip_cidr", "")).strip()

        if not iface or not IFACE_RE.match(iface):
            raise HardwareConfigError(f"invalid_interface:{iface}")
        if protocol not in ALLOWED_LINK_PROTOCOLS:
            raise HardwareConfigError(f"unsupported_protocol:{protocol}")
        if ip_cidr:
            try:
                ipaddress.ip_interface(ip_cidr)
            except ValueError as exc:
                raise HardwareConfigError(f"invalid_ip_cidr:{ip_cidr}") from exc

        cleaned.append({
            "interface": iface,
            "protocol": protocol,
            "target": target,
            "ip_cidr": ip_cidr,
            "label": label or f"{iface}:{protocol}",
        })
    return cleaned


def save_node_hardware(
    node_id: str,
    config: dict[str, Any],
    *,
    operator: str = "admin",
    ledger: MeshStateLedger | None = None,
) -> dict[str, Any]:
    """Validate and commit a node's role prompt, hardware links, and pinout onto MeshStateLedger."""
    active_ledger = ledger or mesh_ledger
    nid = str(node_id or "").strip()
    if not nid:
        raise HardwareConfigError("missing_node_id")

    display_name = str(config.get("display_name", "")).strip()[:80]
    aliases = [str(a).strip()[:60] for a in (config.get("aliases") or []) if str(a).strip()]
    room = str(config.get("room", "")).strip()[:60]
    embodiment_id = str(config.get("embodiment_id", "")).strip()
    role_prompt = str(config.get("role_prompt", "")).strip()[:1000]
    nearby_objects = [str(o).strip()[:60] for o in (config.get("nearby_objects") or []) if str(o).strip()]
    board = str(config.get("board", "esp32")).strip().lower()

    links = validate_links(config.get("links") or [])
    pinout = validate_pinout(board, config.get("pinout") or []) if config.get("pinout") else []

    payload = {
        "node_id": nid,
        "display_name": display_name or nid,
        "aliases": aliases,
        "room": room,
        "embodiment_id": embodiment_id,
        "role_prompt": role_prompt,
        "nearby_objects": nearby_objects,
        "board": board,
        "links": links,
        "pinout": pinout,
        "operator": operator,
    }
    block = active_ledger.append_state_change("mesh.hardware", "SET_NODE_HARDWARE", payload)
    return {"block": block, "hardware": payload}


def get_node_hardware(node_id: str, *, ledger: MeshStateLedger | None = None) -> dict[str, Any]:
    """Reconstruct the latest hardware, role prompt, links, and pinout for a node from the ledger."""
    active_ledger = ledger or mesh_ledger
    latest: dict[str, Any] = {
        "node_id": node_id,
        "display_name": node_id,
        "aliases": [],
        "room": "",
        "embodiment_id": "",
        "role_prompt": "",
        "nearby_objects": [],
        "board": "esp32",
        "links": [],
        "pinout": [],
    }
    for blk in active_ledger.read_blocks():
        payload = blk.get("payload") or {}
        if payload.get("node_id") != node_id:
            continue
        if blk.get("section") == "mesh.nodes" and blk.get("action") == "ENROLL_NODE":
            for k in ("display_name", "aliases", "room", "embodiment_id", "nearby_objects"):
                if payload.get(k):
                    latest[k] = payload[k]
        elif blk.get("section") == "mesh.hardware" and blk.get("action") == "SET_NODE_HARDWARE":
            latest.update({k: payload[k] for k in latest if k in payload})
    return latest
