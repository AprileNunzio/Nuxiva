**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/reference/hardware-and-ports.md) · [🇫🇷 Français](../../fr/reference/hardware-and-ports.md) · [🇪🇸 Español](../../es/reference/hardware-and-ports.md)

# Hardware Compatibility Matrix, Ports & HTTPS

## 1. In Simple Words (For Everyone)
Nuxiva runs on almost anything — from a \$5 ESP32 voice puck to a Raspberry Pi, a Windows gaming PC, or an enterprise Linux server with big GPUs — and keeps every admin screen locked behind automatic HTTPS.

## 2. Hardware Matrix & Network Ports
| Device Class | Recommended Specs | Auto-Detected Telemetry |
|---|---|---|
| **Brain Server (Linux)** | 4+ cores, 16 GB RAM, 8–24 GB GPU (Ollama / Gemma 4) | CPU, RAM, GPU, VRAM, Thermal, Battery (if laptop) |
| **Windows Satellite** | Windows 10/11 | CPU, RAM, NVIDIA/AMD/Intel GPU & VRAM, live GPU % & °C, Battery |
| **Raspberry Pi / Edge** | RPi 4/5 or SBC (2–8 GB RAM) | CPU, RAM, Thermal, IIO Humidity/Pressure, USB Zigbee/BT/Webcam |
| **ESP32 / Micro** | ESP32-S3 | Audio I2S, GPIO/PWM, Battery/Sensors |
| **Robots** | Comau e.DO, UR, Franka, xArm, Dobot, Hobby Arms | URDF joints, Gripper, E-Stop, Force/Vitals |

- **Ports**: `80`/`443` public web apps · `8080` Admin WebOS, REST API & MCP (automatic HTTPS, TLS 1.2/1.3, HSTS, private LAN/VPN only) · `9090` ROSBridge (robot Ethernet) · `11434` local Ollama.

## 3. Technical & Scientific Specification
- TLS ciphers: ECDHE with AES-GCM or ChaCha20-Poly1305; local CA generated during bootstrap.
- Firewall policy restricts `8080` to RFC1918 private subnets and VPN interfaces.
