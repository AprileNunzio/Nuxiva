[🇬🇧 English](../../en/reference/rest-api.md) · [🇮🇹 Italiano](../../it/reference/rest-api.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/reference/rest-api.md)

# Référence API REST (`/api/v5/mesh/*`)

## 1. En termes simples (pour tous)
Les API REST sur le port `8080` permettent à toute application ou script d'interroger la batterie, les capteurs ou de commander un robot en HTTPS.

## 2. Points de terminaison
- `GET /api/v5/mesh/nodes/{node_id}/vitals` · `GET/PUT .../peripherals` · `GET/PUT .../hardware`
- `POST .../calibrate` · `GET/PUT .../scene/{object_name}` · `POST .../execute`
- `POST /api/v5/mesh/sync/heartbeat` · `GET /api/v5/mesh/brain/context` · `GET /api/v5/mesh/bootstrap/{embodiment_id}`

## 3. Spécification technique et scientifique
- Source : `installer_wizard/backend/node_hardware_api.py` (`409` sur `SafetyViolation` / E-Stop).
