[🇬🇧 English](../../en/concepts/anatomical-architecture.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/concepts/anatomical-architecture.md) · [🇪🇸 Español](../../es/concepts/anatomical-architecture.md)

# Architettura Anatomica dell'OS

## 1. Spiegato semplice (per tutti)
Invece di cartelle confuse con sigle incomprensibili, **Nuxiva è organizzato come un essere vivente**:
- **Sensi** (`senses/`): occhi (webcam, mani/gesti), orecchie (microfoni) e interocezione (batteria, temperatura, umidità).
- **Mente** (`mind/`): memoria, ragionamento, Cervello Ollama/Gemma 4 e pianificazione.
- **Riflessi** (`reflexes/`): reazioni istantanee di sicurezza (E-Stop, batteria scarica, surriscaldamento) che scattano in millisecondi senza aspettare il Cervello!
- **Azione** (`action/`): voce, movimento bracci robotici e connettori software.
- **Corpo** (`embodiment/`): la scheda anatomica del dispositivo o robot (URDF + `embodiment.toml`).
- **Habitat** (`habitat/`): stanze, oggetti insegnati (frigo, tavolo) e rete mesh P2P.
- **Sistema Immunitario** (`immune/`): crittografia Zero-Trust, firme Ed25519, sandbox e DNS Shield.

## 2. Architettura visiva
```mermaid
flowchart TB
  Senses["Sensi (Visione, Audio, Parametri Vitali)"] --> Reflexes["Riflessi (Safety Real-Time Rust / E-Stop)"]
  Senses --> Mind["Mente (Cervello LLM + Memoria + Contesto Mesh)"]
  Mind --> Action["Azione (IK Universale + HAL Robot + Voce)"]
  Reflexes -->|Interblocco rigido| Action
  Embodiment["Corpo (URDF + Limiti)"] --> Action
  Immune["Sistema Immunitario (Ed25519 + Sandbox + DNS Shield)"] -.-> Mind
  Immune -.-> Action
```

## 3. Specifica tecnica e scientifica
- Ogni slot anatomico definisce un contratto I/O rigoroso verificato in CI (`test_anatomy_platform.py`).
- Gli algoritmi sono sostituibili a caldo tramite pacchetti `.nxpkg` firmati senza riavviare il supervisore.
- I riflessi girano sul nodo edge locale in modo deterministico, proteggendo il robot anche in caso di caduta del Wi-Fi o del server Brain.
