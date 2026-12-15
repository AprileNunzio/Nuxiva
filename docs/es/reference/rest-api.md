[🇬🇧 English](../../en/reference/rest-api.md) · [🇮🇹 Italiano](../../it/reference/rest-api.md) · [🇫🇷 Français](../../fr/reference/rest-api.md) · **[🇪🇸 Español]**

# Referencia API REST (`/api/v5/mesh/*`)

## 1. En palabras simples (para todos)
Las API REST en el puerto `8080` permiten a cualquier app o script consultar batería/sensores o enviar tareas seguras al robot por HTTPS.

## 2. Endpoints principales
- `GET /api/v5/mesh/nodes/{node_id}/vitals` · `GET/PUT .../peripherals` · `GET/PUT .../hardware`
- `POST .../calibrate` · `GET/PUT .../scene/{object_name}` · `POST .../execute`
- `POST /api/v5/mesh/sync/heartbeat` · `GET /api/v5/mesh/brain/context` · `GET /api/v5/mesh/bootstrap/{embodiment_id}`

## 3. Especificación técnica y científica
- Implementación: `installer_wizard/backend/node_hardware_api.py` (`409` en `SafetyViolation` / E-Stop).
