[🇬🇧 English](../../en/reference/hardware-and-ports.md) · [🇮🇹 Italiano](../../it/reference/hardware-and-ports.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/reference/hardware-and-ports.md)

# Matrice Matérielle, Ports et HTTPS

## 1. En termes simples (pour tous)
Nuxiva fonctionne du microcontrôleur ESP32 au serveur GPU Linux, avec HTTPS automatique sur le port `8080`.

## 2. Ports & Matériel
- **Ports** : `80`/`443` (public), `8080` (Admin WebOS/API/MCP en HTTPS LAN/VPN), `9090` (ROSBridge), `11434` (Ollama).
- **Plateformes** : Linux Brain, Windows Satellite (GPU NVIDIA/AMD/Intel + batterie), Raspberry Pi (USB Zigbee/BT/Webcam + IIO), ESP32, Robots URDF.

## 3. Spécification technique et scientifique
- TLS 1.2/1.3 (ECDHE + AES-GCM / ChaCha20-Poly1305), HSTS et filtrage pare-feu RFC1918.
