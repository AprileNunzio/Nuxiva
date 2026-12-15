[🇬🇧 English](../../en/reference/urdf-and-embodiment.md) · [🇮🇹 Italiano](../../it/reference/urdf-and-embodiment.md) · [🇫🇷 Français](../../fr/reference/urdf-and-embodiment.md) · **[🇪🇸 Español]**

# Referencia URDF, `embodiment.toml` y Controladores HAL

## 1. En palabras simples (para todos)
Un **Embodiment** es el pasaporte físico del robot (geometría URDF y límites seguros de movimiento).

## 2. Perfiles incluidos (`embodiment/`)
`comau_edo`, `robot_template`, `pc_brain`, `pc_linux`, `raspberry_edge`, `esp32_voice`, `smart_hub`, `smartphone`, `tv_android`, `satellite`.

## 3. Especificación técnica y científica
- Esquema: `contracts/schemas/embodiment.schema.json` · Drivers: `simulated`, `comau_edo`, `rosbridge`, `serial_gcode`, `http_rest`.
