[🇬🇧 English](../../en/adr/0002-zero-trust-mesh-ledger.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/adr/0002-zero-trust-mesh-ledger.md) · [🇪🇸 Español](../../es/adr/0002-zero-trust-mesh-ledger.md)

# ADR-0002: Ledger Mesh Zero-Trust con Catena di Hash Ed25519

- **Stato**: Accettato · **Data**: 2026-12-15

## 1. Spiegato semplice (per tutti)
Ogni dispositivo firma i propri messaggi come con un sigillo crittografico e ogni modifica entra in una catena verificabile: nessun intruso può falsificare un comando verso un robot.

## 2. Decisione e conseguenze
- **Contesto**: robot distribuiti su Wi-Fi ed Ethernet non possono fidarsi ciecamente della rete locale.
- **Decisione**: ogni nodo si registra con coppia di chiavi Ed25519, firma gli heartbeat P2P (`mesh_sync.py`) e registra ogni cambio di stato (enrol, revoca, calibrazioni, scena, task robot) nel `MeshStateLedger` concatenato SHA-256.
- **Conseguenze**: revoca istantanea dei nodi, audit antimanomissione e resilienza offline.
