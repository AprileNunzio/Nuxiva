**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/tutorials/quickstart.md) · [🇫🇷 Français](../../fr/tutorials/quickstart.md) · [🇪🇸 Español](../../es/tutorials/quickstart.md)

# 5-Minute Quickstart

## 1. In Simple Words (For Everyone)
Think of **Nuxiva** like a living body for your home or lab:
- Your **main PC** is the **Brain** (it thinks, listens, and remembers).
- Your **Raspberry Pi, laptop, phone, ESP32, or robot** are the **Hands, Eyes, and Ears**.
- When you plug a new device into your Wi-Fi, Nuxiva finds it automatically and asks: *"Do you want to invite this friend into your trusted family?"*

## 2. Practical Guide (Step by Step)
### Step A — Install the Brain on Linux (Ubuntu/Debian)
```bash
git clone https://github.com/AprileNunzio/Nuxiva.git
cd Nuxiva
./install.sh
```
Open your browser at `https://<server-ip>:8080` to complete the 1-minute admin setup and connect local **Ollama** (e.g. `gemma4`).

### Step B — Add a Windows PC, Raspberry Pi, or Robot Node
- **Windows PC**: Run the Nuxiva Windows Satellite installer — it automatically reports CPU, RAM, GPU (NVIDIA/AMD/Intel), VRAM, live GPU load/temp, and battery.
- **Raspberry Pi / Linux Edge**: Run the edge agent; plug in a USB webcam, Bluetooth dongle, or Zigbee stick and it appears automatically in **Control Panel → Network**.
- **Choose Release Channel**: In **Nuxiva Update**, choose `main` (stable) or `beta` (preview robotics & vitals features).

## 3. Technical & Scientific Specification
- **Control Plane**: HTTPS-only on port `8080` (TLS 1.2/1.3, automatic local CA, HSTS). Public web apps on `80`/`443`.
- **Node Discovery & Enrollment**: Zero-Trust pairing with Ed25519 public-key fingerprints recorded in `MeshStateLedger` (`installer_wizard/backend/mesh_provisioner.py`).
- **Autonomous Telemetry**: Every 30s, edge nodes transmit signed heartbeats containing peripherals (`node_peripherals.py`), vitals (`node_vitals.py`), and ledger deltas (`mesh_sync.py`).
