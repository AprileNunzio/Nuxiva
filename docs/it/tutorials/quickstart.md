[🇬🇧 English](../../en/tutorials/quickstart.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/tutorials/quickstart.md) · [🇪🇸 Español](../../es/tutorials/quickstart.md)

# Avvio rapido in 5 minuti

## 1. Spiegato semplice (per tutti)
Immagina **Nuxiva** come un vero corpo vivente per la tua casa o il tuo laboratorio:
- Il tuo **PC principale** è il **Cervello** (pensa, ascolta e ricorda).
- La tua **Raspberry Pi, portatile, telefono, ESP32 o robot** sono le **Mani, gli Occhi e le Orecchie**.
- Quando colleghi un nuovo dispositivo al Wi-Fi, Nuxiva lo scopre da solo e ti chiede: *"Vuoi far entrare questo dispositivo nella tua rete fidata?"*

## 2. Guida pratica (passo dopo passo)
### Passo A — Installa il Cervello su Linux (Ubuntu/Debian)
```bash
git clone https://github.com/AprileNunzio/Nuxiva.git
cd Nuxiva
./install.sh
```
Apri il browser su `https://<ip-server>:8080`, completa la configurazione admin e collega **Ollama** locale (es. `gemma4`).

### Passo B — Aggiungi un PC Windows, una Raspberry Pi o un Robot
- **PC Windows**: avvia il satellite Windows — rileva automaticamente CPU, RAM, GPU (NVIDIA/AMD/Intel), VRAM, carico/temperatura GPU e batteria.
- **Raspberry Pi / Linux Edge**: avvia il nodo edge; collegando una webcam USB o una chiavetta Bluetooth/Zigbee, l'icona e le opzioni compaiono in automatico in **Pannello di Controllo → Rete**.
- **Canale di aggiornamento**: in **Nuxiva Update** scegli `main` (stabile) oppure `beta` (novità robotica e parametri vitali in anteprima).

## 3. Specifica tecnica e scientifica
- **Control Plane**: esclusivamente HTTPS su porta `8080` (TLS 1.2/1.3, CA locale automatica, HSTS). Servizi pubblici su `80`/`443`.
- **Discovery & Enrollment**: accoppiamento Zero-Trust con impronte Ed25519 registrate in `MeshStateLedger` (`installer_wizard/backend/mesh_provisioner.py`).
- **Telemetria autonoma**: ogni 30 s i nodi edge inviano heartbeat firmati con periferiche (`node_peripherals.py`), parametri vitali (`node_vitals.py`) e delta del ledger (`mesh_sync.py`).
