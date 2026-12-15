[🇬🇧 English](../../en/reference/hardware-and-ports.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/reference/hardware-and-ports.md) · [🇪🇸 Español](../../es/reference/hardware-and-ports.md)

# Matrice Compatibilità Hardware, Porte e HTTPS

## 1. Spiegato semplice (per tutti)
Nuxiva gira praticamente ovunque — da un ESP32 da 5€ a una Raspberry Pi, un PC Windows o un server Linux con GPU — e protegge sempre il pannello di controllo con HTTPS automatico.

## 2. Matrice Hardware e Porte di Rete
| Dispositivo | Specifiche consigliate | Telemetria automatica |
|---|---|---|
| **Server Brain (Linux)** | 4+ core, 16 GB RAM, GPU 8–24 GB (Ollama / Gemma 4) | CPU, RAM, GPU, VRAM, Temperature, Batteria (se portatile) |
| **Satellite Windows** | Windows 10/11 | CPU, RAM, GPU NVIDIA/AMD/Intel & VRAM, GPU % e °C live, Batteria |
| **Raspberry Pi / Edge** | RPi 4/5 o SBC (2–8 GB RAM) | CPU, RAM, Temperature, Umidità/Pressione IIO, USB Zigbee/BT/Webcam |
| **ESP32 / Micro** | ESP32-S3 | Audio I2S, GPIO/PWM, Batteria/Sensori |
| **Robot** | Comau e.DO, UR, Franka, xArm, Dobot, Bracci Hobby | Giunti URDF, Gripper, E-Stop, Parametri Vitali |

- **Porte**: `80`/`443` app pubbliche · `8080` Admin WebOS, API REST e MCP (HTTPS automatico, TLS 1.2/1.3, HSTS, solo LAN/VPN) · `9090` ROSBridge (Ethernet robot) · `11434` Ollama locale.

## 3. Specifica tecnica e scientifica
- Cifrari TLS: ECDHE con AES-GCM o ChaCha20-Poly1305; CA locale generata al bootstrap.
- Firewall base limita la porta `8080` alle reti private RFC1918 e VPN.
