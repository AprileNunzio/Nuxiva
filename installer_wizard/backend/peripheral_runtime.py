from __future__ import annotations

import json
import re
import shutil
import subprocess
from pathlib import Path
from typing import Any, Dict, Optional

_SAFE_DEV_RE = re.compile(r"^/dev/[a-zA-Z0-9_./-]+$")
_SAFE_HCI_RE = re.compile(r"^hci[0-9]{1,2}$")
_SAFE_HEX_RE = re.compile(r"^0x[0-9a-fA-F]{4}$")


class PeripheralRuntimeError(ValueError):
    """Raised when a peripheral runtime configuration violates safety rules."""


def apply_peripheral_runtime(
    peripheral_id: str,
    kind: str,
    values: Dict[str, Any],
    *,
    device_path: str = "",
    state_dir: Optional[Path] = None,
    dry_run: bool = False,
) -> Dict[str, Any]:
    """Apply validated runtime config for USB Zigbee, Bluetooth, or other peripherals."""
    base = Path(state_dir) if state_dir else (Path.home() / ".nuxiva" / "peripherals_runtime")
    base.mkdir(parents=True, exist_ok=True)
    kind_norm = kind.strip().lower()

    if kind_norm == "zigbee":
        return _apply_zigbee(base, peripheral_id, values, device_path)
    if kind_norm == "bluetooth":
        return _apply_bluetooth(base, peripheral_id, values, dry_run=dry_run)
    return _apply_generic(base, kind_norm or "generic", peripheral_id, values)


def _apply_zigbee(base: Path, peripheral_id: str, values: Dict[str, Any], device_path: str) -> Dict[str, Any]:
    port = str(values.get("serial_port") or device_path or "/dev/ttyUSB0").strip()
    if not _SAFE_DEV_RE.match(port):
        raise PeripheralRuntimeError(f"invalid_serial_port:{port}")
    channel = int(values.get("channel", 15))
    if not 11 <= channel <= 26:
        raise PeripheralRuntimeError(f"zigbee_channel_out_of_range:{channel}")
    pan_id = str(values.get("pan_id") or "0x1a62").strip()
    if not _SAFE_HEX_RE.match(pan_id):
        raise PeripheralRuntimeError(f"invalid_pan_id:{pan_id}")
    permit_join = bool(values.get("permit_join", False))

    zdir = base / "zigbee"
    zdir.mkdir(parents=True, exist_ok=True)
    yaml_text = (
        f"# Managed by Nuxiva peripheral_runtime ({peripheral_id})\n"
        f"permit_join: {'true' if permit_join else 'false'}\n"
        f"serial:\n"
        f"  port: {port}\n"
        f"advanced:\n"
        f"  channel: {channel}\n"
        f"  pan_id: {pan_id}\n"
    )
    cfg_path = zdir / f"{re.sub(r'[^a-zA-Z0-9_-]', '_', peripheral_id)}.yaml"
    cfg_path.write_text(yaml_text, encoding="utf-8")
    return {
        "applied": True,
        "bridge": "zigbee",
        "config_path": str(cfg_path),
        "port": port,
        "channel": channel,
        "pan_id": pan_id,
        "permit_join": permit_join,
    }


def _apply_bluetooth(base: Path, peripheral_id: str, values: Dict[str, Any], *, dry_run: bool) -> Dict[str, Any]:
    adapter = str(values.get("adapter") or "hci0").strip()
    if not _SAFE_HCI_RE.match(adapter):
        raise PeripheralRuntimeError(f"invalid_bluetooth_adapter:{adapter}")
    alias = str(values.get("alias") or "Nuxiva Node").strip()[:48]
    discoverable = bool(values.get("discoverable", False))
    pairable = bool(values.get("pairable", True))

    bdir = base / "bluetooth"
    bdir.mkdir(parents=True, exist_ok=True)
    cfg_path = bdir / f"{adapter}.json"
    payload = {"peripheral_id": peripheral_id, "adapter": adapter, "alias": alias, "discoverable": discoverable, "pairable": pairable}
    cfg_path.write_text(json.dumps(payload, indent=2, ensure_ascii=False), encoding="utf-8")

    bluez_invoked = False
    btctl = shutil.which("bluetoothctl")
    if btctl and not dry_run:
        cmds = [
            [btctl, "power", "on"],
            [btctl, "discoverable", "on" if discoverable else "off"],
            [btctl, "pairable", "on" if pairable else "off"],
        ]
        for cmd in cmds:
            try:
                subprocess.run(cmd, check=False, timeout=3, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                bluez_invoked = True
            except Exception:
                break
    return {
        "applied": True,
        "bridge": "bluez",
        "config_path": str(cfg_path),
        "adapter": adapter,
        "bluez_invoked": bluez_invoked,
    }


def _apply_generic(base: Path, kind: str, peripheral_id: str, values: Dict[str, Any]) -> Dict[str, Any]:
    safe_kind = re.sub(r"[^a-zA-Z0-9_-]", "_", kind)
    safe_id = re.sub(r"[^a-zA-Z0-9_-]", "_", peripheral_id)
    target_dir = base / safe_kind
    target_dir.mkdir(parents=True, exist_ok=True)
    cfg_path = target_dir / f"{safe_id}.json"
    cfg_path.write_text(json.dumps(values, indent=2, ensure_ascii=False), encoding="utf-8")
    return {"applied": True, "bridge": safe_kind, "config_path": str(cfg_path)}
