# Nuxiva Universal Mesh & Multi-Device Installation Guide

Nuxiva is designed as a single **distributed autonomous assistant**: one encrypted mesh core that installs on radically different hardware — from a \$5 ESP32 voice satellite to a GPU workstation or a humanoid robot — provisioning **only the modules required for that device tier** and synchronizing all port **8080** sections via a verifiable hash-chained ledger.

---

## 1. The 5 Universal Device Tiers

Each device selects (or auto-detects) its profile in `embodiment/<device>/embodiment.toml`:

| Tier | Embodiment | Hardware | Local Modules Installed | Offloaded to Mesh | Maximum Allowed Scopes |
|---|---|---|---|---|---|
| **0** | `esp32_voice` | ESP32 (mic + speaker) | Mesh lite, wakeword, audio stream, GPIO | STT, LLM, TTS, memory | `audio.capture`, `audio.playback`, `gpio.status` |
| **1** | `tv_android` | Smart TV (APK) | Mesh, audio/denoise, Android TV UI, reflexes | LLM, memory, CAD | `audio.*`, `display.render`, `mesh.sync` |
| **1** | `smart_hub` | Nest Hub / Kiosk | Mesh, audio, presence, kiosk UI, reflexes | LLM, memory, training | `audio.*`, `display.render`, `habitat.read`, `mesh.sync` |
| **1** | `raspberry_edge` | Raspberry Pi | Mesh, audio, light vision, domotics, guard | LLM, training | `audio.*`, `vision.capture`, `habitat.control`, `gpio.status`, `mesh.sync` |
| **2** | `smartphone` | Android / iOS | Mesh, ledger replica, working memory, offline reflexes, UI | Heavy LLM, home domotics | `audio.*`, `vision.capture`, `display.render`, `habitat.control`, `mesh.sync` |
| **3** | `robot_template` | Physical Robot | Mesh, ledger replica, URDF `SafetyGuard`, CAN/RS-485, Rust hand/finger engine | Heavy LLM, global memory | `audio.*`, `vision.capture`, `actuators.bounded`, `safety.estop`, `mesh.sync` |
| **4** | `pc_brain` / `pc_linux` | Workstation / GPU | Full stack: Ollama LLMs, deep memory, 3D Studio, NVR, Store, Ledger | None (coordinator) | `*` (Brain authority) |

Inspect any device's exact installation plan on port 8080:
```bash
GET /api/anatomy/mesh/plans
GET /api/anatomy/mesh/plan/esp32_voice
```

---

## 2. Step-by-Step Installation Per Device

### A. PC Brain (Primary Coordinator — Linux Debian/Ubuntu)
1. Install Nuxiva on your primary workstation/server:
   ```bash
   ./install.sh
   export NUXIVA_EMBODIMENT=pc_brain
   ```
2. Open **http://<pc-ip>:8080** → **Nuxiva Update** to pick your update channel (`main` stable default, or `beta` for preview testing).
3. In **Algorithms → Module Selector**, click **Hardware Auto-Fit** to match engines to your CPU/RAM/GPU.

### B. ESP32 Voice Satellite (Tier 0)
1. Wire an I2S microphone (e.g. INMP441) and I2S amplifier/speaker (e.g. MAX98357A).
2. Build and flash the signed firmware from `client_satellite/microcontrollers/esp32/` (see `scripts/esp32_sign_release.py`).
3. Enroll the node via port 8080 (`POST /api/anatomy/mesh/nodes/enroll` with `embodiment_id: "esp32_voice"`).
4. **Zero-Trust guarantee:** Tier 0 devices only receive `audio.capture`, `audio.playback`, and `gpio.status`. Physical extraction of flash memory can never access the vault, shell, cameras, or robot actuators.

### C. Smart TV (Android APK) & Smart Hub / Nest Display (Tier 1)
1. **Smart TV**: install the APK built from `client_apk/` and pair via QR code on port 8080 (`embodiment_id: "tv_android"`).
2. **Smart Hub**: point a kiosk display to `https://<pc-ip>` or deploy `smart_hub` on a touch SBC.
3. Audio is captured and denoised locally, sent encrypted to the Brain, and widgets render on screen.

### D. Raspberry Pi Edge Gateway (Tier 1)
1. Install 64-bit Debian/Raspberry Pi OS and run `./install.sh` with `NUXIVA_EMBODIMENT=raspberry_edge`.
2. Hardware Auto-Fit automatically applies `low_power` profile on <= 4 GB RAM boards.
3. Attach Zigbee/Matter dongles, USB mics, or bind home IP cameras in `habitat/homes/<home>/bindings.toml`.

### E. Smartphone Portable Nuxiva (Android / iOS — Tier 2)
1. Install from `client_apk/` or `client_ios/` and enroll (`embodiment_id: "smartphone"`).
2. Uses low-latency LAN mesh at home and encrypted VPN/Peer-Net tunnel + encrypted offline cache when away.

### F. Physical Robot (Head, Arms, Hands, Legs — Tier 3)
1. Follow [ROBOT_CORE_GUIDE.md](ROBOT_CORE_GUIDE.md) to define `embodiment/<robot>/embodiment.toml` + `robot.urdf`.
2. Runs local `reflexes/`, URDF `SafetyGuard`, persistent E-Stop, `CAN`/`RS-485` drivers, and the pure-Rust hand/finger intelligence crate (`senses/vision/gesture/algorithms/nuxiva_hand_intelligence`).

---

## 3. Hash-Chained Port 8080 State Sync (Blockchain / Mesh Ledger)

Every change performed on port **8080** is appended by `MeshStateLedger` (`installer_wizard/backend/mesh_provisioner.py`, aligned with `native/crates/peer-ledger` and `crdt-core`) as a **SHA-256 hash-chained block**:

- **Algorithms**: `SELECT_ALGORITHM`, `SET_PROFILE`, `AUTOFIT_PROFILE`
- **Nuxiva Store**: `INSTALL_NXPKG` (recording author Ed25519 fingerprint)
- **Nuxiva Update**: `SET_POLICY` (including `main` / `beta` channel)
- **Robot Safety**: `SET_ESTOP`
- **Mesh Membership**: `ENROLL_NODE`, `REVOKE_NODE`

Any node can audit the chain (`GET /api/anatomy/mesh/ledger`). Tampering with any historical block immediately fails `verify_chain()` with `LedgerIntegrityError`.

---

## 4. Zero-Trust Defense & Instant Kill Switch

1. **Enforced scope ceilings**: `validate_tier_scopes()` rejects any attempt by a lower-tier device (e.g. ESP32 or TV) to request robot actuator or Brain scopes.
2. **Instant revocation**: if a phone is lost or a satellite behaves anomalously:
   ```bash
   POST /api/anatomy/mesh/nodes/revoke
   {"node_id": "phone_mario", "reason": "lost_device"}
   ```
   The `REVOKE_NODE` block propagates across the mesh and cuts off that node's key everywhere.
3. **Zero Proof-of-Work overhead**: lightweight private hash-chain verified in microseconds on Raspberry Pi, phones, and workstations alike.
