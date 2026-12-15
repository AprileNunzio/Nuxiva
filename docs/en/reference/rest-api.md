**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/reference/rest-api.md) · [🇫🇷 Français](../../fr/reference/rest-api.md) · [🇪🇸 Español](../../es/reference/rest-api.md)

# REST API Reference (`/api/v5/mesh/*`)

## 1. In Simple Words (For Everyone)
An API is like a **menu at a restaurant**: any app, script, or robot can order information (like battery level) or actions (like opening the fridge) using standard HTTPS requests on port `8080`.

## 2. Endpoints Table (Admin Bearer Auth on `:8080`)
| Method | Path | Purpose |
|---|---|---|
| `GET` | `/api/v5/mesh/nodes/{node_id}/vitals` | Battery %, charging, thermal zones, IIO humidity/pressure/ambient temp, active reflexes |
| `GET` | `/api/v5/mesh/nodes/{node_id}/peripherals` | Auto-detected USB peripherals (Zigbee, Bluetooth, Webcam, Serial) |
| `PUT` | `/api/v5/mesh/nodes/{node_id}/peripherals/{pid}/config` | Save & apply/queue peripheral config (`kind`, `values`, `device_path`) |
| `GET` / `PUT` | `/api/v5/mesh/nodes/{node_id}/hardware` | Node display name, aliases, room, embodiment, pinout, driver config |
| `POST` | `/api/v5/mesh/nodes/{node_id}/calibrate` | Run `hand_eye`, `joints_homing`, or `audio_env` calibration |
| `GET` | `/api/v5/mesh/nodes/{node_id}/scene` | List taught 3D scene objects & supported HAL drivers |
| `PUT` | `/api/v5/mesh/nodes/{node_id}/scene/{object_name}` | Teach a physical object (`handle_xyz`, `hinge_xy`, `open_angle_deg`, `interior_xyz`, `deliver_xyz`) |
| `POST` | `/api/v5/mesh/nodes/{node_id}/execute` | Execute closed-loop robot task (`action`, `item`, `source`, `dry_run`, `speed_pct`) |
| `POST` | `/api/v5/mesh/sync/heartbeat` | Ingest Ed25519-signed edge heartbeat (peripherals, vitals, ledger delta) |
| `GET` | `/api/v5/mesh/brain/context` | Compiled LLM mesh context (nodes, vitals, reflexes, tools) |
| `GET` | `/api/v5/mesh/bootstrap/{embodiment_id}` | Bootstrap manifest for a device/robot class |

## 3. Technical & Scientific Specification
- Implementation: `installer_wizard/backend/node_hardware_api.py`.
- Error codes: `400` invalid payload/calibration, `401` signature/auth failure, `404` node/embodiment not found, `409` `SafetyViolation` (URDF limit or active E-Stop).
