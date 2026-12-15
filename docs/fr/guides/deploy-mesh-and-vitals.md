[🇬🇧 English](../../en/guides/deploy-mesh-and-vitals.md) · [🇮🇹 Italiano](../../it/guides/deploy-mesh-and-vitals.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/guides/deploy-mesh-and-vitals.md)

# Déployer le Mesh P2P, Périphériques USB et Signes Vitaux

## 1. En termes simples (pour tous)
Chaque nœud Nuxiva ressent automatiquement sa **batterie**, sa **température**, son **humidité** et ses **clés USB** (Zigbee, Bluetooth, Webcam). Sous 15 % de batterie ou au-dessus de 80 °C, ses réflexes de survie protègent le matériel automatiquement.

## 2. Guide pratique
- Signes vitaux : `GET /api/v5/mesh/nodes/<node_id>/vitals`
- Périphériques USB : `GET /api/v5/mesh/nodes/<node_id>/peripherals`

## 3. Spécification technique et scientifique
- Linux (`node_vitals.py`) : `power_supply`, `thermal_zone`/`hwmon`, capteurs IIO (`humidity_percent`, `pressure_hpa`, `ambient_temp_c`).
- Windows (`windows_assistant`) : `GetSystemPowerStatus`, `nvidia-smi` + WMI `Win32_VideoController`.
- Réflexes : `low_power`, `block_heavy_tasks`, `return_to_dock` synchronisés dans le contexte du Cerveau.
