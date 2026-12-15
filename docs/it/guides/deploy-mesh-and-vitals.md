[🇬🇧 English](../../en/guides/deploy-mesh-and-vitals.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/guides/deploy-mesh-and-vitals.md) · [🇪🇸 Español](../../es/guides/deploy-mesh-and-vitals.md)

# Rete Mesh P2P, Periferiche USB e Parametri Vitali

## 1. Spiegato semplice (per tutti)
Proprio come il tuo corpo sente se sei stanco, accaldato o hai qualcosa in mano, ogni nodo Nuxiva sente da solo la propria **batteria**, **temperatura**, **umidità** e le **periferiche USB collegate**.
- Colleghi una **pendrive USB Bluetooth** o **Zigbee** a una Raspberry → l'icona e tutte le opzioni compaiono in automatico!
- Installi Nuxiva su un **portatile o robot a batteria** → **Pannello di Controllo → Rete** mostra automaticamente batteria, carica, temperatura e umidità (nascondendo i sensori assenti).
- Se la batteria scende ≤ 15% (non in carica) o la temperatura supera 80 °C, scattano i **riflessi di sopravvivenza** (`low_power`, blocco task pesanti, `return_to_dock`) e il Cervello ne viene informato!

## 2. Guida pratica
- **Leggi i parametri vitali**: `GET /api/v5/mesh/nodes/<node_id>/vitals`
- **Leggi le periferiche USB**: `GET /api/v5/mesh/nodes/<node_id>/peripherals`
- **Configura una periferica remota**: `PUT /api/v5/mesh/nodes/<node_id>/peripherals/<id>/config` (recapitata via heartbeat P2P firmato).

## 3. Specifica tecnica e scientifica
- **Scanner Linux zero-config** (`installer_wizard/backend/node_vitals.py`):
  - Batteria: `/sys/class/power_supply/*` (%, carica, volt, ampere).
  - Termica: `/sys/class/thermal/thermal_zone*` + `/sys/class/hwmon/hwmon*/temp*_input`.
  - Ambiente: `/sys/bus/iio/devices/iio:device*` (umidità %, pressione hPa, temperatura ambiente °C — BME280, SHT31, DHT22).
- **Telemetria Windows** (`client_satellite/windows_assistant/`): `GetSystemPowerStatus`, `nvidia-smi` + fallback WMI `Win32_VideoController` (GPU NVIDIA/AMD/Intel, VRAM, RAM, carico/temperatura GPU live).
- **Riflessi di sopravvivenza**: `battery_critical` (≤ 15% in scarica), `thermal_throttle` (≥ 80 °C), `thermal_critical` (≥ 90 °C), applicati in `robot_orchestrator.py` e iniettati nel Cervello tramite `brain_mesh_context.py`.
