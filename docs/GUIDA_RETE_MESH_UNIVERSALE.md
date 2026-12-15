# Guida Universale Nuxiva Mesh & Installazione Multi-Dispositivo

Nuxiva è progettato come un unico **assistente autonomo distribuito**: un solo nucleo a rete mesh che si installa su dispositivi molto diversi tra loro (da un ESP32 da 5 € a un PC con GPU o un robot umanoide) scaricando **solo i moduli necessari** a quel dispositivo e sincronizzando tutte le sezioni della porta **8080** tramite un registro crittografico verificabile (blockchain leggera / hash-chain).

---

## 1. I 5 Tier universali e cosa viene installato

Ogni dispositivo sceglie (o rileva automaticamente) il proprio `embodiment` in `embodiment/<dispositivo>/embodiment.toml`:

| Tier | Embodiment | Dispositivo | Moduli installati in locale | Delegato alla Mesh | Scope massimi ammessi |
|---|---|---|---|---|---|
| **0** | `esp32_voice` | ESP32 (mic + cassa) | Mesh lite, wakeword, audio stream, GPIO | STT, LLM, TTS, memoria | `audio.capture`, `audio.playback`, `gpio.status` |
| **1** | `tv_android` | Smart TV (APK) | Mesh, audio/denoise, UI Android TV, riflessi | LLM, memoria, CAD | `audio.*`, `display.render`, `mesh.sync` |
| **1** | `smart_hub` | Nest Hub / Display | Mesh, audio, presenza, UI Kiosk, riflessi | LLM, memoria, training | `audio.*`, `display.render`, `habitat.read`, `mesh.sync` |
| **1** | `raspberry_edge` | Raspberry Pi | Mesh, audio, visione leggera, domotica, guard | LLM, training | `audio.*`, `vision.capture`, `habitat.control`, `gpio.status`, `mesh.sync` |
| **2** | `smartphone` | Android / iOS | Mesh, replica ledger, memoria breve, riflessi offline, UI | LLM pesante, domotica remota | `audio.*`, `vision.capture`, `display.render`, `habitat.control`, `mesh.sync` |
| **3** | `robot_template` | Robot fisico | Mesh, replica ledger, URDF `SafetyGuard`, motori CAN/RS-485, visione/mani Rust | LLM pesante, memoria globale | `audio.*`, `vision.capture`, `actuators.bounded`, `safety.estop`, `mesh.sync` |
| **4** | `pc_brain` / `pc_linux` | PC / Server GPU | Tutto: LLM Ollama, memoria profonda, Studio 3D, NVR, Store, Ledger | Nessuno (coordinatore) | `*` (autorità Brain) |

Puoi ispezionare in ogni momento il piano esatto per qualsiasi dispositivo tramite API su porta 8080:
```bash
GET /api/anatomy/mesh/plans
GET /api/anatomy/mesh/plan/esp32_voice
```

---

## 2. Come installare Nuxiva su ogni dispositivo

### A. PC Brain (Coordinatore principale — Linux Debian/Ubuntu)
1. Installa Nuxiva sul PC principale (preferibilmente con GPU NVIDIA/AMD o 16+ GB RAM):
   ```bash
   ./install.sh
   export NUXIVA_EMBODIMENT=pc_brain
   ```
2. Apri il pannello **http://<ip-pc>:8080** → **Nuxiva Update** per scegliere il canale (`main` stabile di default, oppure `beta` per testare le anteprime).
3. In **Algoritmi → Selettore Moduli** premi **Auto-Fit Hardware**: Nuxiva sceglie automaticamente i motori adatti a CPU/RAM/GPU.

### B. ESP32 (Microfono + Cassa vocale in ogni stanza — Tier 0)
1. Collega microfono I2S (es. INMP441) e amplificatore/cassa I2S (es. MAX98357A) all'ESP32.
2. Compila e carica il firmware firmato da `client_satellite/microcontrollers/esp32/` (vedi `scripts/esp32_sign_release.py`).
3. Arruola il nodo sulla porta 8080 (`POST /api/anatomy/mesh/nodes/enroll` con `embodiment_id: "esp32_voice"`).
4. **Sicurezza garantita:** l'ESP32 riceve solo gli scope `audio.capture`, `audio.playback`, `gpio.status`. Anche se qualcuno lo stacca fisicamente e legge la flash, non può accedere al vault, alla shell, alle telecamere o ai motori di un robot.

### C. Smart TV Android (APK) e Nest Hub / Display (Tier 1)
1. **Smart TV**: installa l'APK costruito da `client_apk/` (disponibile nelle Release GitHub) e associa la TV al PC Brain tramite QR code sulla porta 8080 (`embodiment_id: "tv_android"`).
2. **Nest Hub / Display da tavolo**: avvia il browser Kiosk verso `https://<ip-pc>` oppure installa Nuxiva in modalità `smart_hub` su un SBC con schermo touch.
3. I comandi vocali vengono catturati localmente, ripuliti con `senses/hearing/denoise` e inviati cifrati al Brain; le risposte e i widget appaiono sullo schermo.

### D. Raspberry Pi (Nodo Edge / Gateway Domotico — Tier 1)
1. Installa Debian/Raspberry Pi OS 64-bit e avvia `./install.sh` con `NUXIVA_EMBODIMENT=raspberry_edge`.
2. Il profilo `low_power` viene applicato automaticamente da Auto-Fit Hardware.
3. Collega sensori Zigbee/Matter, microfoni USB o telecamere IP di casa (configurate in `habitat/homes/<casa>/bindings.toml`): il Raspberry fa da ponte locale a bassissimo consumo verso il Brain.

### E. Smartphone Android / iOS (Nuxiva Portatile — Tier 2)
1. Installa l'app da `client_apk/` (Android) o `client_ios/` (iOS) e arruola il telefono (`embodiment_id: "smartphone"`).
2. **A casa**: usa la rete LAN/mesh a bassa latenza.
3. **Fuori casa**: mantiene una cache cifrata locale + riflessi rapidi offline e si collega al PC Brain di casa tramite tunnel cifrato (VPN/Peer-Net) senza esporre porte aperte su Internet.

### F. Robot fisico con testa, braccia, mani e gambe (Tier 3)
1. Crea `embodiment/<tuo_robot>/embodiment.toml` + `robot.urdf` seguendo la guida dedicata [GUIDA_NUCLEO_ROBOT.md](GUIDA_NUCLEO_ROBOT.md).
2. Il robot esegue in locale `reflexes/`, `SafetyGuard` (limiti giunti URDF + E-Stop persistente), i driver `CAN`/`RS-485` e il motore Rust per mani/dita (`senses/vision/gesture/algorithms/nuxiva_hand_intelligence`).
3. Delega i modelli LLM pesanti al PC Brain sulla mesh; se perde il Wi-Fi, rimane al 100% sicuro grazie ai riflessi locali.

---

## 3. Sincronizzazione delle sezioni 8080 stile Blockchain / Mesh

Tutte le modifiche fatte sulla porta **8080** vengono registrate da `MeshStateLedger` (`installer_wizard/backend/mesh_provisioner.py`, integrato con `native/crates/peer-ledger` e `crdt-core`) come **blocchi concatenati con hash SHA-256**:

- **Sezione Algoritmi**: `SELECT_ALGORITHM`, `SET_PROFILE`, `AUTOFIT_PROFILE`
- **Sezione Nuxiva Store**: `INSTALL_NXPKG` (con fingerprint della chiave Ed25519 dell'autore)
- **Sezione Nuxiva Update**: `SET_POLICY` (incluso il canale `main` / `beta`)
- **Sezione Sicurezza / Robot**: `SET_ESTOP`
- **Sezione Rete Mesh**: `ENROLL_NODE` e `REVOKE_NODE`

Ogni nodo della mesh verifica la catena (`GET /api/anatomy/mesh/ledger`): se un solo byte di un blocco storico viene alterato, `verify_chain()` solleva `LedgerIntegrityError` e blocca la sincronizzazione.

---

## 4. Difesa Zero-Trust e Kill Switch

1. **Zero escalation di permessi**: `validate_tier_scopes()` impedisce a livello di codice che un dispositivo di Tier inferiore (es. ESP32 o TV) ottenga scope riservati a Robot o Brain.
2. **Kill Switch istantaneo**: se perdi lo smartphone o un nodo si comporta in modo sospetto, chiama:
   ```bash
   POST /api/anatomy/mesh/nodes/revoke
   {"node_id": "phone_mario", "reason": "dispositivo smarrito"}
   ```
   Il blocco `REVOKE_NODE` si propaga subito sulla catena e tutti gli altri dispositivi della mesh tagliano fuori quel nodo.
3. **Nessun mining, zero sprechi**: è una hash-chain privata firmata Ed25519, consuma microsecondi di CPU e gira anche su Raspberry Pi e smartphone.
