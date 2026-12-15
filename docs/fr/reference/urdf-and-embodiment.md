[🇬🇧 English](../../en/reference/urdf-and-embodiment.md) · [🇮🇹 Italiano](../../it/reference/urdf-and-embodiment.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/reference/urdf-and-embodiment.md)

# Référence URDF, `embodiment.toml` et Pilotes HAL

## 1. En termes simples (pour tous)
Un **Embodiment** est la carte d'identité physique du robot (géométrie URDF et limites de sécurité).

## 2. Profils intégrés (`embodiment/`)
`comau_edo`, `robot_template`, `pc_brain`, `pc_linux`, `raspberry_edge`, `esp32_voice`, `smart_hub`, `smartphone`, `tv_android`, `satellite`.

## 3. Spécification technique et scientifique
- Schéma : `contracts/schemas/embodiment.schema.json` · Pilotes : `simulated`, `comau_edo`, `rosbridge`, `serial_gcode`, `http_rest`.
