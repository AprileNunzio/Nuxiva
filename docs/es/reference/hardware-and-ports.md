[🇬🇧 English](../../en/reference/hardware-and-ports.md) · [🇮🇹 Italiano](../../it/reference/hardware-and-ports.md) · [🇫🇷 Français](../../fr/reference/hardware-and-ports.md) · **[🇪🇸 Español]**

# Matriz de Hardware, Puertos y HTTPS

## 1. En palabras simples (para todos)
Nuxiva funciona desde un ESP32 hasta un servidor GPU Linux, con HTTPS automático en el puerto `8080`.

## 2. Puertos y Plataformas
- **Puertos**: `80`/`443` (público), `8080` (Admin WebOS/API/MCP en HTTPS LAN/VPN), `9090` (ROSBridge), `11434` (Ollama).
- **Hardware**: Linux Brain, Windows Satellite (GPU NVIDIA/AMD/Intel + batería), Raspberry Pi (USB Zigbee/BT/Webcam + IIO), ESP32, Robots URDF.

## 3. Especificación técnica y científica
- TLS 1.2/1.3 (ECDHE + AES-GCM / ChaCha20-Poly1305), HSTS y cortafuegos RFC1918.
