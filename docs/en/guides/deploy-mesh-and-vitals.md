**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/guides/deploy-mesh-and-vitals.md) · [🇫🇷 Français](../../fr/guides/deploy-mesh-and-vitals.md) · [🇪🇸 Español](../../es/guides/deploy-mesh-and-vitals.md)

# Deploy P2P Mesh, USB Peripherals & Node Vitals

## 1. In Simple Words (For Everyone)
Just like your body knows when you are tired, too hot, or holding something in your hand, every Nuxiva node feels its own **battery**, **temperature**, **humidity**, and **plugged-in USB devices**.
- Plug a **USB Bluetooth** or **Zigbee** stick into a Raspberry Pi → its icon and settings appear automatically!
- Put Nuxiva on a **laptop or battery-powered robot** → **Control Panel → Network** automatically displays the battery icon, charging state, temperature, and humidity (hiding any sensor that doesn't exist).
- If battery drops ≤ 15% (not charging) or temperature reaches ≥ 80 °C, the node activates **survival reflexes** (`low_power`, pauses heavy robot tasks, signals `return_to_dock`) and informs the Brain!

## 2. Practical Guide
- **Check Vitals via REST**: `GET /api/v5/mesh/nodes/<node_id>/vitals`
- **Check USB Peripherals**: `GET /api/v5/mesh/nodes/<node_id>/peripherals`
- **Configure a USB Zigbee / Bluetooth Dongle**: `PUT /api/v5/mesh/nodes/<node_id>/peripherals/<id>/config` (queued automatically over signed P2P heartbeats for remote nodes!).

## 3. Technical & Scientific Specification
- **Zero-Config Linux Scanner** (`installer_wizard/backend/node_vitals.py`):
  - Battery: `/sys/class/power_supply/*` (capacity %, charging status, voltage V, current A).
  - Thermal: `/sys/class/thermal/thermal_zone*` + `/sys/class/hwmon/hwmon*/temp*_input`.
  - Environment: `/sys/bus/iio/devices/iio:device*` (humidity %, pressure hPa, ambient °C — BME280, SHT31, DHT22).
- **Windows Telemetry** (`client_satellite/windows_assistant/`): `GetSystemPowerStatus` (battery), `nvidia-smi` + WMI `Win32_VideoController` fallback (NVIDIA/AMD/Intel GPU, VRAM, RAM, live GPU load & temp).
- **Survival Reflexes**: `evaluate_reflexes()` → `battery_critical` (≤ 15% discharging), `thermal_throttle` (≥ 80 °C), `thermal_critical` (≥ 90 °C) enforced in `robot_orchestrator.py` and injected into Brain LLM via `brain_mesh_context.py`.
