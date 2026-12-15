[🇬🇧 English](../../en/tutorials/quickstart.md) · [🇮🇹 Italiano](../../it/tutorials/quickstart.md) · [🇫🇷 Français](../../fr/tutorials/quickstart.md) · **[🇪🇸 Español]**

# Inicio rápido en 5 minutos

## 1. En palabras simples (para todos)
Imagina **Nuxiva** como un cuerpo vivo para tu casa o laboratorio:
- Tu **PC principal** es el **Cerebro** (piensa, escucha y recuerda).
- Tu **Raspberry Pi, portátil, móvil, ESP32 o robot** son las **Manos, los Ojos y los Oídos**.
- Cuando conectas un dispositivo nuevo al Wi-Fi, Nuxiva lo detecta solo y te pregunta si quieres unirlo a tu red de confianza.

## 2. Guía práctica (paso a paso)
### Paso A — Instala el Cerebro en Linux (Ubuntu/Debian)
```bash
git clone https://github.com/AprileNunzio/Nuxiva.git
cd Nuxiva
./install.sh
```
Abre `https://<ip-servidor>:8080`, completa la configuración y conecta **Ollama** local (p. ej. `gemma4`).

### Paso B — Añade un PC Windows, una Raspberry Pi o un Robot
- **PC Windows**: ejecuta el satélite Windows — reporta automáticamente CPU, RAM, GPU (NVIDIA/AMD/Intel), VRAM, carga/temperatura GPU y batería.
- **Raspberry Pi / Linux Edge**: conecta una webcam USB o un dongle Zigbee/Bluetooth; aparecerá automáticamente en **Panel de Control → Red**.
- **Canal de actualización**: en **Nuxiva Update**, elige `main` (estable) o `beta` (vista previa robótica).

## 3. Especificación técnica y científica
- **Plano de control**: HTTPS exclusivo en puerto `8080` (TLS 1.2/1.3, CA local, HSTS). Servicios públicos en `80`/`443`.
- **Enrolamiento Zero-Trust**: huellas Ed25519 registradas en `MeshStateLedger` (`installer_wizard/backend/mesh_provisioner.py`).
- **Telemetría autónoma**: latidos firmados cada 30 s con periféricos (`node_peripherals.py`), signos vitales (`node_vitals.py`) y deltas del ledger (`mesh_sync.py`).
