**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/concepts/anatomical-architecture.md) · [🇫🇷 Français](../../fr/concepts/anatomical-architecture.md) · [🇪🇸 Español](../../es/concepts/anatomical-architecture.md)

# Anatomical OS Architecture

## 1. In Simple Words (For Everyone)
Instead of messy folders full of cryptic names, **Nuxiva is organized like a living creature**:
- **Senses** (`senses/`): eyes (cameras, gestures), ears (microphones), touch, and interoception (battery, temperature, humidity).
- **Mind** (`mind/`): memory, reasoning, Ollama/Gemma 4 Brain, planning.
- **Reflexes** (`reflexes/`): instant safety reactions (E-Stop, low battery, overheating) that happen in milliseconds without waiting for the Brain!
- **Action** (`action/`): speaking, moving robotic arms, driving software connectors.
- **Embodiment** (`embodiment/`): the physical body blueprint (URDF + `embodiment.toml`).
- **Habitat** (`habitat/`): your home, rooms, taught objects (fridge, table), and P2P mesh network.
- **Immune** (`immune/`): Zero-Trust encryption, Ed25519 signatures, sandbox, and DNS Shield.

## 2. Visual Architecture
```mermaid
flowchart TB
  Senses["Senses (Vision, Audio, Vitals)"] --> Reflexes["Reflexes (Rust Real-Time Safety / E-Stop)"]
  Senses --> Mind["Mind (Brain LLM + Memory + Mesh Context)"]
  Mind --> Action["Action (Universal IK + Robot HAL + Voice)"]
  Reflexes -->|Hard Interlock| Action
  Embodiment["Embodiment (URDF + Limits)"] --> Action
  Immune["Immune (Ed25519 + Sandbox + DNS Shield)"] -.-> Mind
  Immune -.-> Action
```

## 3. Technical & Scientific Specification
- Every anatomical slot defines a strict I/O contract validated by `installer_wizard/tests/test_anatomy_platform.py`.
- Algorithms can be hot-swapped per slot via signed `.nxpkg` bundles without restarting the supervisor.
- Reflexes execute on the local edge node with deterministic latency, guaranteeing physical safety even if Wi-Fi or the Brain server drops offline.
