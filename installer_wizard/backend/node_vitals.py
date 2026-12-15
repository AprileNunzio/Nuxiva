from __future__ import annotations

import glob
from pathlib import Path
from typing import Any

BATTERY_CRITICAL_PCT = 15.0
TEMP_THROTTLE_C = 80.0
TEMP_CRITICAL_C = 90.0


def _read(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8").strip()
    except OSError:
        return ""


def _num(path: Path) -> float | None:
    raw = _read(path)
    try:
        return float(raw)
    except ValueError:
        return None


def read_battery(sys_base: Path) -> dict[str, Any] | None:
    """First real battery under /sys/class/power_supply (laptops, UPS HATs, robot BMS)."""
    for supply in sorted(glob.glob(str(sys_base / "class" / "power_supply" / "*"))):
        base = Path(supply)
        if _read(base / "type").lower() != "battery":
            continue
        percent = _num(base / "capacity")
        if percent is None:
            continue
        status = _read(base / "status").lower()
        volt_uv = _num(base / "voltage_now")
        current_ua = _num(base / "current_now")
        return {
            "percent": percent,
            "charging": status in ("charging", "full"),
            "status": status or "unknown",
            "voltage_v": round(volt_uv / 1e6, 2) if volt_uv is not None else None,
            "current_a": round(current_ua / 1e6, 2) if current_ua is not None else None,
            "source": base.name,
        }
    return None


def read_temperatures(sys_base: Path) -> dict[str, float]:
    temps: dict[str, float] = {}
    for zone in sorted(glob.glob(str(sys_base / "class" / "thermal" / "thermal_zone*"))):
        value = _num(Path(zone) / "temp")
        if value is not None:
            label = _read(Path(zone) / "type") or Path(zone).name
            temps[label] = round(value / 1000.0, 1)
    for temp_file in sorted(glob.glob(str(sys_base / "class" / "hwmon" / "hwmon*" / "temp*_input"))):
        value = _num(Path(temp_file))
        if value is not None:
            chip = _read(Path(temp_file).parent / "name") or Path(temp_file).parent.name
            temps.setdefault(f"{chip}:{Path(temp_file).name}", round(value / 1000.0, 1))
    return temps


def read_environment(sys_base: Path) -> dict[str, float]:
    """Humidity (%), pressure (hPa) and ambient temperature from IIO sensors (BME280, SHT31, DHT22)."""
    env: dict[str, float] = {}
    for dev in sorted(glob.glob(str(sys_base / "bus" / "iio" / "devices" / "iio:device*"))):
        base = Path(dev)
        hum = _num(base / "in_humidityrelative_input")
        if hum is not None:
            env.setdefault("humidity_percent", round(hum / 1000.0, 1))
        press = _num(base / "in_pressure_input")
        if press is not None:
            env.setdefault("pressure_hpa", round(press * 10.0, 1))
        amb = _num(base / "in_temp_input")
        if amb is not None:
            env.setdefault("ambient_temp_c", round(amb / 1000.0, 1))
    return env


def evaluate_reflexes(vitals: dict[str, Any]) -> dict[str, Any]:
    """Survival reflexes: low battery or overheating switch the node to the low_power profile."""
    reflexes: list[str] = []
    battery = vitals.get("battery")
    if battery and not battery.get("charging") and battery["percent"] <= BATTERY_CRITICAL_PCT:
        reflexes.append("battery_critical")
    hottest = max((vitals.get("temperatures") or {}).values(), default=None)
    if hottest is not None and hottest >= TEMP_CRITICAL_C:
        reflexes.append("thermal_critical")
    elif hottest is not None and hottest >= TEMP_THROTTLE_C:
        reflexes.append("thermal_throttle")
    heavy_blocked = bool(reflexes)
    return {
        "active": reflexes,
        "profile": "low_power" if heavy_blocked else "default",
        "block_heavy_tasks": heavy_blocked,
        "return_to_dock": "battery_critical" in reflexes,
    }


def scan_node_vitals(sys_root: Path | None = None) -> dict[str, Any]:
    """Zero-configuration interoception snapshot of the local node."""
    sys_base = sys_root or Path("/sys")
    vitals: dict[str, Any] = {
        "battery": read_battery(sys_base),
        "temperatures": read_temperatures(sys_base),
        "environment": read_environment(sys_base),
    }
    temps = vitals["temperatures"]
    vitals["temp_c"] = max(temps.values()) if temps else None
    vitals["reflexes"] = evaluate_reflexes(vitals)
    return vitals
