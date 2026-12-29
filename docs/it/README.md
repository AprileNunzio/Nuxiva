[🇬🇧 English](../en/README.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../fr/README.md) · [🇪🇸 Español](../es/README.md)

# Nuxiva — Meta-OS Cognitivo Distribuito e Framework Robotico (Italiano)

> **Cos'è Nuxiva tecnicamente?** Nuxiva è un **Meta-OS Cognitivo Distribuito e Framework Robotico Poliglotta Zero-Trust** (Rust · C/C++ · Python · TypeScript). Come ROS, è un *Meta-OS* che gira sopra Linux, Windows, Android ed ESP32 — unificando in una sola piattaforma **Middleware Mesh Zero-Trust**, **Framework Robotico & AI** (IK URDF, HAL multi-robot, Visione 3D, sandbox `.nxpkg`) e **WebOS Control Plane**.

> **Da un bambino a uno scienziato**: ogni pagina parte da una spiegazione semplicissima, passa alla guida pratica copia-incolla e arriva alle specifiche scientifiche e ingegneristiche complete.

## 1. Tutorial (Imparare facendo)
- [Avvio rapido in 5 minuti](tutorials/quickstart.md) — Installa il Cervello (Ollama/Gemma 4) e collega il primo nodo.
- [Il tuo primo braccio robotico ("Ferro Vecchio")](tutorials/first-robot-arm.md) — Raspberry Pi + Webcam USB + Comau e.DO che prende una birra dal frigo.

## 2. Guide pratiche (How-To)
- [Integrare qualsiasi robot (economico o enterprise)](guides/integrate-any-robot.md) — URDF + Comau e.DO, ROS1/ROS2, Serial G-code/ESP32, HTTP REST o Simulatore.
- [Visione 3D, Hand-Eye e Insegnamento Scena](guides/vision-hand-eye-scene.md) — Calibra la webcam USB, trova oggetti con Gemma 4 Vision e insegna maniglie/frigo.
- [Creare e firmare pacchetti algoritmo `.nxpkg`](guides/build-nxpkg-algorithm.md) — Sviluppa, testa in sandbox, firma e sostituisci algoritmi a caldo.
- [Rete Mesh P2P, Periferiche USB e Parametri Vitali](guides/deploy-mesh-and-vitals.md) — Rilevamento automatico Zigbee/Bluetooth/Webcam, batteria, temperatura, umidità e riflessi.

## 3. Concetti (Architettura e Teoria)
- [Architettura Anatomica dell'OS](concepts/anatomical-architecture.md) — Sensi, Mente, Riflessi, Azione, Corpo, Habitat e Sistema Immunitario.
- [Stack Poliglotta per la Robotica](concepts/polyglot-robotics-stack.md) — Perché Nuxiva unisce Rust, C/C++, Python e TypeScript.
- [Sicurezza Deterministica e Zero-Trust](concepts/safety-and-zero-trust.md) — SafetyGuard URDF, E-Stop persistente, Ledger Ed25519 e DNS Shield.
- [Cinematica Universale e Visual Servoing](concepts/kinematics-and-servoing.md) — IK Levenberg-Marquardt 3×3, archi sportelli e ciclo chiuso di verifica.

## 4. Reference Tecnico (Specifiche e Contratti)
- [Reference API REST (`/api/v5/mesh/*`)](reference/rest-api.md) — Endpoint esatti, payload JSON e codici di stato.
- [URDF, `embodiment.toml` e Driver HAL](reference/urdf-and-embodiment.md) — Schema formale e parametri di configurazione.
- [Matrice Hardware, Porte e HTTPS](reference/hardware-and-ports.md) — PC, Windows, Raspberry Pi, ESP32, Android/TV, Robot e regole firewall TLS.
- [Client MCP, WebOS, Connettori e CI](reference/mcp-webos-and-ci.md) — MCP per Claude/Cursor/VS Code, app WebOS, bridge software e canali `main`/`beta`.

## 4b. Piani di sviluppo
- [NVR Argo: piano di potenziamento della videosorveglianza](nvr/00-panoramica-e-confronto.md) — studio di Viseron, moduli, API/MCP, sicurezza zero-trust, prestazioni e fasi.

## 5. Architecture Decision Records (ADR)
- [ADR-0001: Core Real-Time in Rust + Orchestrazione AI in Python](adr/0001-polyglot-rust-python.md)
- [ADR-0002: Ledger Mesh Zero-Trust con Catena di Hash Ed25519](adr/0002-zero-trust-mesh-ledger.md)
- [ADR-0003: Extension Points, Provider Chains and External Repositories](adr/0003-extension-points-and-provider-chains.md)
- [ADR-0005: NVR Argo, videosorveglianza con autocalibrazione](adr/0005-nvr-argo.md)
- [ADR-0006: Nodi e dispositivi, nucleo congelato](adr/0006-nodi-e-dispositivi.md)
