[🇬🇧 English](../../en/reference/rest-api.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/reference/rest-api.md) · [🇪🇸 Español](../../es/reference/rest-api.md)

# Reference API REST (`/api/v5/mesh/*`)

## 1. Spiegato semplice (per tutti)
Un'API è come il **menu di un ristorante**: qualsiasi app, script o robot può chiedere informazioni (come la batteria) o ordinare azioni (come prendere una bottiglia) tramite chiamate HTTPS sulla porta `8080`.

## 2. Tabella Endpoint (Autenticazione Admin Bearer su `:8080`)
| Metodo | Percorso | Funzione |
|---|---|---|
| `GET` | `/api/v5/mesh/nodes/{node_id}/vitals` | Batteria %, carica, temperature, umidità/pressione/ambiente IIO, riflessi attivi |
| `GET` | `/api/v5/mesh/nodes/{node_id}/peripherals` | Periferiche USB rilevate automaticamente (Zigbee, Bluetooth, Webcam, Serial) |
| `PUT` | `/api/v5/mesh/nodes/{node_id}/peripherals/{pid}/config` | Salva e applica/accoda configurazione periferica (`kind`, `values`, `device_path`) |
| `GET` / `PUT` | `/api/v5/mesh/nodes/{node_id}/hardware` | Nome vocale, alias, stanza, embodiment, pinout, configurazione driver |
| `POST` | `/api/v5/mesh/nodes/{node_id}/calibrate` | Avvia calibrazione `hand_eye`, `joints_homing` o `audio_env` |
| `GET` | `/api/v5/mesh/nodes/{node_id}/scene` | Elenco oggetti 3D insegnati e driver HAL supportati |
| `PUT` | `/api/v5/mesh/nodes/{node_id}/scene/{object_name}` | Insegna un oggetto fisico (`handle_xyz`, `hinge_xy`, `open_angle_deg`, `interior_xyz`, `deliver_xyz`) |
| `POST` | `/api/v5/mesh/nodes/{node_id}/execute` | Esegue task robotico a ciclo chiuso (`action`, `item`, `source`, `dry_run`, `speed_pct`) |
| `POST` | `/api/v5/mesh/sync/heartbeat` | Riceve heartbeat edge firmato Ed25519 (periferiche, vitals, delta ledger) |
| `GET` | `/api/v5/mesh/brain/context` | Contesto mesh compilato per il Cervello LLM (nodi, vitals, riflessi, tool) |
| `GET` | `/api/v5/mesh/bootstrap/{embodiment_id}` | Manifesto di bootstrap per una classe dispositivo/robot |

## 3. Specifica tecnica e scientifica
- Implementazione: `installer_wizard/backend/node_hardware_api.py`.
- Codici HTTP: `400` payload/calibrazione non valida, `401` firma/auth fallita, `404` nodo/embodiment assente, `409` `SafetyViolation` (limite URDF o E-Stop attivo).
