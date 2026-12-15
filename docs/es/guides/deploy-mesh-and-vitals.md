[🇬🇧 English](../../en/guides/deploy-mesh-and-vitals.md) · [🇮🇹 Italiano](../../it/guides/deploy-mesh-and-vitals.md) · [🇫🇷 Français](../../fr/guides/deploy-mesh-and-vitals.md) · **[🇪🇸 Español]**

# Desplegar Mesh P2P, Periféricos USB y Signos Vitales

## 1. En palabras simples (para todos)
Cada nodo Nuxiva siente automáticamente su **batería**, **temperatura**, **humedad** y **dispositivos USB** (Zigbee, Bluetooth, Webcam). Si la batería baja ≤ 15 % o supera 80 °C, los reflejos de supervivencia protegen el equipo de forma autónoma.

## 2. Guía práctica
- Signos vitales: `GET /api/v5/mesh/nodes/<node_id>/vitals`
- Periféricos USB: `GET /api/v5/mesh/nodes/<node_id>/peripherals`

## 3. Especificación técnica y científica
- Linux (`node_vitals.py`): `power_supply`, `thermal_zone`/`hwmon`, sensores IIO (`humidity_percent`, `pressure_hpa`, `ambient_temp_c`).
- Windows (`windows_assistant`): `GetSystemPowerStatus`, `nvidia-smi` + WMI `Win32_VideoController`.
- Reflejos: `low_power`, `block_heavy_tasks`, `return_to_dock` inyectados en el Cerebro LLM.
