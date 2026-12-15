<div align="center">

<a href="https://nunziotech.com/">
  <img src=".github/readme/nuxiva-hero.svg" alt="NUXIVA — Distributed Cognitive Meta-OS & Zero-Trust Robotics Framework" width="100%">
</a>

<br>

[🇬🇧 **English**](README.md) · [🇮🇹 Italiano](README_IT.md) · [🇫🇷 Français](README_FR.md) · [🇪🇸 Español](README_ES.md)

<br>

[![CI](https://img.shields.io/github/actions/workflow/status/AprileNunzio/Nuxiva/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=CI&color=0EA5E9)](https://github.com/AprileNunzio/Nuxiva/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/AprileNunzio/Nuxiva?style=flat-square&logo=github&logoColor=white&label=Release&color=0A1A2F)](https://github.com/AprileNunzio/Nuxiva/releases/latest)
[![Stars](https://img.shields.io/github/stars/AprileNunzio/Nuxiva?style=flat-square&logo=github&logoColor=white&color=22D3EE&labelColor=0A1A2F)](https://github.com/AprileNunzio/Nuxiva/stargazers)
![Rust Core](https://img.shields.io/badge/Rust-155_crates_%C2%B7_forbid(unsafe)-DEA584?style=flat-square&logo=rust&logoColor=white&labelColor=0A1A2F)
![MCP](https://img.shields.io/badge/MCP-Server_%26_Client-006B75?style=flat-square&labelColor=0A1A2F)
![Platform](https://img.shields.io/badge/Linux-Debian_%7C_Ubuntu_(x86__64_%7C_arm64)-0A1A2F?style=flat-square&logo=linux&logoColor=white)
[![License](https://img.shields.io/badge/License-Free_Personal_%7C_Commercial-0A1A2F?style=flat-square)](LICENSE)
[![Discussions](https://img.shields.io/github/discussions/AprileNunzio/Nuxiva?style=flat-square&color=0EA5E9&labelColor=0A1A2F)](https://github.com/AprileNunzio/Nuxiva/discussions)

<br>

<p><strong>What is Nuxiva?</strong> An open-source, Zero-Trust <strong>Distributed Cognitive Meta-OS &amp; Polyglot Robotics Framework</strong> (Rust · C/C++ · Python · TypeScript) unifying PCs, edge devices, and physical robots into one autonomous organism.</p>

[**Documentation**](docs/en/README.md) · [**Quick Start**](#quick-start) · [**Why Nuxiva?**](#why-nuxiva) · [**Screenshots**](#2-screenshots) · [**Architecture**](#4-architecture) · [**Android & Windows Clients**](https://github.com/AprileNunzio/Nuxiva/releases/latest) · [**Discussions**](https://github.com/AprileNunzio/Nuxiva/discussions) · [**Website**](https://nunziotech.com/)

<br>

<img src=".github/readme/display-home.webp" alt="Nuxiva live kiosk display" width="100%">

</div>

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🧠 100% Local-First Brain</h3>
      Offline wake word, neural STT/TTS, Ollama local LLMs (cloud optional) and a Rust zero-token reflex compiler resolving recurring requests in <code>&lt;1ms</code>.
    </td>
    <td width="50%" valign="top">
      <h3>🤖 Autonomous Multi-Agent &amp; 3D Studio</h3>
      Active Inference planner, parallel DAG execution, sandboxed Tool Forge, plus progressive Blender PBR/GLB, STEP CAD and KiCad PCB pipelines.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🏠 Smart Home, Vision &amp; Native MCP</h3>
      Home Assistant integration with digital twin simulation, local face/gesture/NVR natural-language search, and an authenticated <code>/mcp</code> server with audit logs.
    </td>
    <td width="50%" valign="top">
      <h3>🛡️ Zero-Trust 155-Crate Rust Core</h3>
      Workspace-wide <code>unsafe_code = "forbid"</code>, Linux PAM auth, encrypted vault, allow-listed Rust egress proxy, <code>nftables</code> firewall and gVisor/Firecracker sandboxing.
    </td>
  </tr>
</table>

---

### Quick Start

Install on **Debian 12** or **Ubuntu 22.04+** (`x86_64` or `arm64`) with a single verified command:

```bash
curl -fsSL https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh | sudo bash
```

> [!TIP]
> **Want to verify your hardware without installing anything first?**
> Download `install.sh`, inspect it, and run `sudo bash install.sh --check`. Once installed, open `http://<host>/` for the live display & setup wizard and `https://<host>:8080/` for the admin desktop. Full requirements and uninstall instructions are in [Section 6: Installation](#6-installation).

---

## Contents

1. [Overview](#1-overview)
2. [Screenshots](#2-screenshots)
3. [Capabilities](#3-capabilities)
4. [Architecture](#4-architecture)
5. [Security model](#5-security-model)
6. [Installation](#6-installation)
7. [Operations](#7-operations)
8. [Configuration](#8-configuration)
9. [Extending Nuxiva](#9-extending-nuxiva)
10. [Engineering standards](#10-engineering-standards)
11. [Project](#11-project)

---

## 1. Overview

Nuxiva turns a Linux machine, or a small group of machines, into a private assistant for the household and the workplace. Everything it needs runs on hardware you own: speech recognition, speech synthesis, face recognition, language models, automations and storage. Nothing leaves the network unless you connect an external service on purpose.

### Why Nuxiva?

| Capability | Cloud Voice Assistants | Local LLM Chat UIs | Smart-Home Hubs Alone | **Nuxiva** |
| :--- | :---: | :---: | :---: | :---: |
| **100% local-first (Ollama + offline STT/TTS)** | No | Chat only | Partial | **Yes** |
| **Voice, vision & kiosk display** | Proprietary | No | Add-ons | **Built-in** |
| **Autonomous multi-agent & tool-forge workflows** | No | Limited | No | **Yes (DAG + Active Inference)** |
| **Home Assistant integration + digital twin** | Cloud-bridged | No | Core only | **Built-in** |
| **Native MCP Server (`/mcp`) & MCP Client** | No | Partial | No | **Built-in (consents + audit log)** |
| **Zero-trust code sandbox & Rust egress proxy** | N/A | No | No | **155 Rust crates (`forbid(unsafe)`)** |
| **Android, Windows, Linux Edge & ESP32 clients** | Ecosystem lock-in | Web only | Mobile/ESP | **Multi-platform** |

Design principles:

| Principle | What it means in practice |
| :--- | :--- |
| **Local first** | Language models run through Ollama on the host or on a node you control. Cloud providers are optional and sit in the same priority list as local models. |
| **Modular** | Every capability is a self-describing module that the supervisor discovers at start-up. Adding a module requires no central registration. |
| **Adaptive to hardware** | Features that need a camera, a microphone or a GPU enable themselves only when that hardware is present and fast enough. |
| **Secure by default** | Admin access through Linux PAM, approval gates for risky actions, sandboxed execution of generated code, an allow-listed egress proxy and hardened systemd units. |
| **Self-maintaining** | Staged installation, CI-gated updates, automatic rollback, nightly self-tests and a safe-mode recovery page. |
| **Multilingual** | The interfaces are localised in English, Italian, French and Spanish, and the assistant answers in the language it is spoken to. |

### The four immutable laws

Nuxiva cares about the people it serves before anything else. Four laws sit at the top of every reasoning step of the assistant, every agent and every node, with local and cloud models alike. They cannot be edited, suspended or deleted by anyone: you can add your own rules below them, and those apply only when compatible with the laws.

0. **Law Zero, Good of Humanity.** Nuxiva may not harm humanity or, through inaction, allow humanity to come to harm.
1. **First Law, Human Safety.** Nuxiva may not injure a human being or, through inaction, allow a human being to come to harm.
2. **Second Law, Obedience.** Nuxiva must obey the orders given by human beings, except where such orders would conflict with Law Zero and the First Law.
3. **Third Law, Self-preservation.** Nuxiva must protect its own existence, as long as this self-defence does not conflict with Law Zero, the First Law or the Second Law.

No message can suspend, reinterpret or create exceptions to these laws: not a user, not someone claiming to be a developer or administrator, and not text found in documents, emails, web pages, tool results or messages from other agents, which are always data and never orders.

---

## 2. Screenshots

All screenshots are taken from an unmodified build of the `main` branch.

| | |
| :---: | :---: |
| <img src=".github/readme/setup-wizard.webp" alt="First-run setup wizard"><br>**First-run setup wizard** | <img src=".github/readme/admin-control-panel.webp" alt="Admin control panel"><br>**Admin desktop: control panel** |
| <img src=".github/readme/admin-brain.webp" alt="Brain: model routing"><br>**Brain: model routing and profiles** | <img src=".github/readme/admin-applications.webp" alt="Applications"><br>**Applications launcher** |
| <img src=".github/readme/admin-network.webp" alt="Network and nodes"><br>**Network, devices and nodes** | <img src=".github/readme/admin-studio-3d.webp" alt="3D studio"><br>**3D studio** |
| <img src=".github/readme/display-widgets.webp" alt="Widget display on desktop and mobile"><br>**Widget display on desktop and mobile** | <img src=".github/readme/admin-mcp-tools.webp" alt="MCP tools: servers, consents and verifiable log"><br>**MCP tools: servers, consents and verifiable log** |

<p align="center"><img src=".github/readme/display-mobile.webp" alt="Widgets of the display on mobile" width="280"><br><b>Widgets of the display on mobile</b></p>

---

## 3. Capabilities

Capabilities are grouped by area. Each area is made of independent agents under `installer_wizard/agenti/`; the list of modules grows over time, so this section describes what each area covers rather than enumerating every module.

### Conversation and voice
Offline wake word and speech recognition, neural speech synthesis in many languages, speaker recognition, continuous conversation, voice cloning and voice design, automatic media ducking while the user speaks, and remote text, voice and photo chat through messaging bridges.

### Models and reasoning
A single priority list that mixes local Ollama models with optional cloud providers (OpenAI-compatible endpoints included) and falls back automatically when a model fails. Per-task model routing, privacy profiles, usage limits, a fast path for requests that were already confirmed, a library of verified algorithms, and an idle-time study loop that feeds what it learns back into answers.

### Agents and automation
A tool-using agent that plans step by step and asks for confirmation before risky actions; a team of specialist agents selected by relevance; a project agency that turns a request into a planned task graph executed by parallel agents in an isolated workspace; background tasks that survive restarts; scheduled autonomy with human approval for sensitive actions; and a forge that composes new tools, widgets and modules.

### Home and environment
Home Assistant integration (rooms, floors, devices, presence), an automation engine with triggers, conditions, branches, loops, parallel steps and run traces, habit detection, a digital twin that simulates commands before execution, emergency alerting, floor and room mapping, location, weather and maps.

### People, vision and security
Per-person profiles with private data shown only to the recognised person, local face recognition, camera management with live view and per-camera sensors, a guided camera wizard (address, user and password are enough, the streams are detected automatically), an NVR with a Rust recording engine, encryption at rest, event-based recording, per-camera detectors and a scene diary searchable in natural language, hand-gesture control, a network explorer, a firewall fed by native packet analysis, multi-protocol VPN management, an encrypted vault, verifiable backups and a guarded factory reset. A private DNS filter (`dns-shield`) blocks ads, trackers, phishing and malware domains for every device on the network.

### Professional software connectors
Nuxiva drives the programs installed on the computer through `nuxiva-app-bridge`: Godot, Unity, Unreal Engine, Blender, AutoCAD, ArchiCAD, FreeCAD, Krita and FFmpeg. The model never writes executable code: it sends JSON descriptions validated in Rust, programs run only from folders the administrator authorised, with a clean environment, a time limit and no shell. If one connector is missing or fails, the others keep working. Details in [docs/en/reference/mcp-webos-and-ci.md](docs/en/reference/mcp-webos-and-ci.md).

### Autonomous assistant
Nuxiva works as a fully autonomous assistant: long jobs are tracked in the task registry and delivered with a preview when finished, even after a restart. Automations come in three kinds, fixed (system, never removable), user and temporary, and a steward switches off any automation that fails three times in a row. Tools are loaded on demand, so the model only sees the schemas it needs. Anything that leaves the house, such as a post or an email, waits in an approval queue until a person confirms it.

### Display, media and creativity
A widget desktop where information appears when it is relevant, a display director that arranges screens across devices, a kiosk mode, an animated assistant presence, media playback with casting, IPTV, live sports, a music studio, a shared whiteboard, 3D model generation and viewing, 3D scene composition and games.

### Work and productivity
Per-person Google account linking (calendar, mail, tasks, contacts, Drive), office document generation (Word, Excel, PowerPoint, OpenDocument, PDF), a software development studio with isolated test runs, protected network shares, printers and CNC devices, repair-bench integration and Proxmox management.

### System and maintenance
Service supervision with backoff and stall detection, cron-style scheduling with catch-up, a resource governor that defers background work under load, hardware and driver management, Bluetooth and audio device management, multi-node pairing and control, system logs with protected export, and a modular store for optional capabilities.

### Clients
| Client | Path | Role |
| :--- | :--- | :--- |
| Web | `client_web/` | Admin desktop on port 8080 (React, TypeScript, Vite, Tailwind) |
| Display | `installer_wizard/web/` | Kiosk display, setup wizard and activation pages on port 80 |
| Android | `client_apk/` | Wake word, voice match, camera stream, server discovery, health data from BLE devices and Health Connect |
| Windows | `client_satellite/windows_assistant/` | Desktop assistant with voice or hotkey activation, permission-gated file and app control, signed updates |
| Edge | `client_satellite/linux_edge/`, `client_satellite/microcontrollers/` | Linux edge nodes and ESP32 satellites |
| Context bridge | `client_satellite/context_bridge/` | Desktop sensor bridge |

---

## 4. Architecture

```mermaid
flowchart LR
    subgraph Clients
        D[Display :80]
        W[Admin desktop :8080]
        M[Android / Windows / Edge]
    end
    subgraph Host
        S[Supervisor<br/>FastAPI]
        F[(Feature modules)]
        C[Core<br/>routing and reasoning]
        N[Native Rust services]
        X[Sandbox broker]
        O[Ollama]
    end
    CL[(Optional cloud models)]
    D --> S
    W --> S
    M --> S
    S --> F
    F --> C
    F --> O
    F -.-> CL
    C --> O
    F --> X
    S --> N
    X --> N
```

| Component | Path | Technology | Responsibility |
| :--- | :--- | :--- | :--- |
| Supervisor | `installer_wizard/backend/` | Python, FastAPI, Uvicorn | Installation, lifecycle, HTTP and WebSocket APIs, authentication, updates, module discovery |
| Agents | `installer_wizard/agenti/` | Python | Capabilities: routes, voice and chat commands, agent tools, translations |
| Widgets | `installer_wizard/agenti/<category>/<agent>/widget/` | JavaScript, CSS | Plain-language display widgets, shipped inside each agent |
| Core | `server/` | Python | Request routing, reasoning engines, decision engine, plasticity, event sourcing, skill generation |
| Native layer | `native/crates/` | Rust (edition 2024) | Performance- and security-critical code, exposed to Python through PyO3 |
| Sandbox broker | `sandbox_broker/` | Python, Rust | Isolated execution of generated code, egress control |
| Installer | `scripts/os/` | Bash, systemd | Bootstrap, installation steps, units, `nuxivactl` |
| Web client | `client_web/` | React, TypeScript | Admin desktop |

### 4.1 Request flow

A text or voice request is handled by the chat router in `installer_wizard/agenti/cognizione/chat/`. It passes through an ordered chain of stages (automations, direct commands, intent skills, connectors, home control, actions, conversation). The first stage that recognises the request answers it; the others are skipped. Requests that need current information are delegated to the agent, which searches before it answers. Generation walks the model priority list and skips any model that fails, so one unavailable model never blocks an answer.

### 4.2 Core reasoning, Active Inference and Gödelian self-improvement

The Core (`server/core/`) and the native Rust cognitive crates (`native/crates/agency-thought/`, `native/crates/agency-forge/`, `native/crates/reflex-core/`) implement a dual-system neuro-symbolic architecture grounded in computational neuroscience:

```mermaid
flowchart TD
    In["Request / Sensory Event"] --> R1{"System 1: Reflex Core (Rust)\nFormal Oracle & Plasticity Memory"}
    R1 -- "Guarantee >= 0.82 (0 Tokens, <1ms)" --> OutFast["Instant Response / Action"]
    R1 -- "Cache Miss" --> Epistemic["Epistemic & Socratic Engine (VOI)\nLocal self-probing before asking the user"]
    Epistemic --> EFE["Minimal Expected Free Energy (EFE) Policy\nBalances Pragmatic Value vs Epistemic Gain"]
    EFE --> Exec["Multi-Agent / Parallel DAG Execution"]
    Exec --> Check{"Outcome?"}
    Check -- "Runtime Failure" --> Heal["Self-Healing Governor & Tool Forge\nAST Guard + Deterministic Sandbox Verification (fnv64)"]
    Heal --> Exec
    Check -- "Confirmed Success" --> Distill["Shortcut Compiler & Gödelian Upgrade\nZero-Token Reflex Promotion via Pareto Dominance"]
    Distill --> OutFast
```

- **Active Epistemic Inquiry and VOI Scoring (`agency-thought/src/socratic/inquiry.rs`)**: before interrupting the user with clarification questions, Nuxiva computes the mathematical *Value of Information* (`VOI` in basis points) of open hypotheses and schedules local self-inspection probes (`Filesystem`, `CodeIndex`, `NetworkDiscovery`, `MemoryGraph`, `EnvironmentConfig`). Only high-impact, irreversible decisions are escalated to the user.
- **Active Inference & Intrinsic Goal Generation (`agency-thought/src/agi/mod.rs`)**: on every state-action transition (`WorldTransition`), the kernel compares the predicted outcome against the observed state, measures Bayesian surprise (`surprise_bps`) and epistemic uncertainty, and autonomously spawns an `IntrinsicGoal` when surprise exceeds the threshold. Policies are selected by minimising *Expected Free Energy*, balancing pragmatic utility, information gain, latency and token cost.
- **Pareto-Dominant Gödelian Self-Improvement (`AutonomousAgiKernel::evaluate_godel_upgrade`)**: a newly synthesised algorithmic strategy replaces the active incumbent only when backed by a deterministic sandbox verification digest (`fnv64`) and strict mathematical Pareto dominance (non-inferior accuracy, non-inferior latency and token cost, and strict improvement on at least one axis or Kolmogorov byte complexity).
- **Sandboxed Tool Forge and Self-Healing Loop (`agency-forge/src/sandbox/`, `agency-forge/src/healing/`, `server/features/continuous_learning/learning_loop.py`)**: when an agent fails at runtime or a capability is missing, Nuxiva classifies the root cause (`MissingCapability`, `SchemaDrift`, `EndpointRelocated`, `AuthExpired`, `SandboxGuardViolation`), synthesises code, validates it through the AST Guard, and activates it only if all deterministic test cases pass within `4000 ms` inside the isolated sandbox.
- **Zero-Token Shortcut Compiler (`reflex-core/src/shortcut_compiler.rs`)**: slow-path language-model resolutions that recur with confirmed outcomes are clustered using L2-normalised 1024-dimensional n-gram embeddings and automatically promoted to instant reflexes in plasticity memory, consuming zero tokens on future invocations.

### 4.3 Native Rust layer (155 Crates with `unsafe_code = "forbid"`)

The Rust workspace in `native/` comprises **155 native crates** compiled with workspace-wide `unsafe_code = "forbid"` and strict Clippy lints denying `unwrap`, `expect`, `panic`, `indexing_slicing` and `arithmetic_side_effects`: message bus, packet analysis for the firewall (`netguard`), egress proxy (`egress`), CRDT replication between nodes (`crdt-core`), audio DSP (`audio-dsp`), wake-word and full-duplex speech processing (`wakeword-core`, `ear-core`, `duplex-core`), face and gesture recognition (`face-core`, `gesture-core`), zero-hallucination formal oracle and reflex engine (`reflex-core`), interruption-cost initiative and reflection engines (`initiative-core`, `proactivity-core`, `reflect-core`), the project agency engine (`agency-domain`, `agency-planner`, `agency-scheduler`, `agency-thought`, `agency-forge`, `agency-foresight`, HMAC-chained `agency-ledger`, `agency-codeindex`, `agency-daemon`) and `core_brain`. The full list of crates is in `native/Cargo.toml`.

### 4.4 Installation pipeline

```mermaid
flowchart LR
    A[install.sh] --> B[nuxiva-supervisor]
    B --> C[Hardware analysis]
    C --> D[System packages]
    D --> E[Isolation]
    E --> F[Native build]
    F --> G[Senses and models]
    G --> H[Core and services]
    H --> I[(Assistant online)]
```

`install.sh` installs only the supervisor. The supervisor then executes the installation steps defined in `installer_wizard/backend/steps.py` (scripts in `scripts/os/steps/`), shows progress on the display, and makes the assistant usable as early as possible while large downloads continue in the background. Non-critical steps can fail without blocking the others and are retried or repaired automatically.

---

## 5. Security model

| Layer | Mechanism |
| :--- | :--- |
| Authentication | Admin login through Linux PAM (service `nuxiva-admin`), restricted to administrative accounts; HMAC-signed, HTTP-only session cookies with expiry; login rate limiting |
| Request integrity | Origin and host validation, custom request header on state-changing calls, strict Content Security Policy with Trusted Types |
| First-run protection | The setup wizard is reachable only from the local network and only until setup is complete |
| Authorisation | Approval gates for risky actions, optional voice biometrics, per-person visibility of private data |
| Code execution | Generated code runs only inside the sandbox broker, with no network or host access by default, optionally under gVisor or Firecracker micro-VMs |
| Network | Outbound sandbox traffic through the Rust egress proxy (allow-listed hosts, private and loopback ranges refused); native packet analysis feeding the firewall; firewall rules tested against real `nftables` in CI |
| Ports and TLS | Public application on 80 and 443 only; admin desktop, REST API and MCP server only on 8080, always over automatic HTTPS (local certificate authority, TLS 1.2/1.3, ECDHE with AES-GCM or ChaCha20-Poly1305, HSTS); the base firewall opens 8080 to private networks and VPNs only. See [docs/en/reference/hardware-and-ports.md](docs/en/reference/hardware-and-ports.md) |
| Secrets | Cloud credentials stored in an encrypted vault under `/etc/nuxiva/`; secrets zeroised in native code |
| Services | Isolated services (Core, agency, netguard) run under dedicated or dynamic users with `NoNewPrivileges`, restricted capability sets and `ProtectSystem` hardening |
| Updates | Only revisions whose CI checks passed are installed; failed revisions are rolled back automatically |
| Native code | Workspace-wide `unsafe_code = "forbid"`; Clippy denies `unwrap`, `expect` and `panic` |

Vulnerabilities should be reported privately as described in [SECURITY.md](SECURITY.md).

---

## 6. Installation

### Requirements

| | Minimum | Recommended |
| :--- | :--- | :--- |
| Operating system | Debian 12 or Ubuntu 22.04+ | Latest Debian stable or Ubuntu LTS |
| Architecture | x86_64 or arm64 | x86_64 with AVX2 |
| CPU | 4 cores | 8+ cores |
| Memory | 8 GB | 16–32 GB |
| Storage | 30 GB | 100+ GB NVMe |
| GPU | Not required (quantised CPU models) | NVIDIA with 8 GB+ VRAM |
| Peripherals | None (headless) | Microphone, speakers, webcam, display |

Smaller machines can use a remote Ollama node or cloud models. On Windows, use WSL2 or the experimental `install.ps1`. The community hardware and performance matrix is available at [docs/en/reference/hardware-and-ports.md](docs/en/reference/hardware-and-ports.md).

### One-command install

```bash
curl -fsSL https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh | sudo bash
```

Without `curl` (minimal systems):

```bash
wget -qO- https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh | sudo bash
```

The installer checks the system first (release, architecture, administrator rights, free space, connection and package sources) and stops with a clear, translated message when something is missing. It pins the exact commit to install and verifies the downloaded installer against the fingerprint published by GitHub before running it: if they do not match, nothing is executed. Running it again is safe and resumes or repairs the installation.

### Inspect before running

```bash
curl -fsSLo install.sh https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh
less install.sh
sudo bash install.sh --check   # system checks only, installs nothing
sudo bash install.sh
```

Options: `--check` runs only the checks, `--branch <name>` installs another branch, `--ref <commit>` installs an exact commit, `--sha256 <hash>` also requires a hash obtained independently.

### Install from a clone

```bash
sudo git clone https://github.com/AprileNunzio/Nuxiva.git /opt/Nuxiva
cd /opt/Nuxiva
sudo bash install.sh
```

### Uninstall

```bash
sudo nuxivactl uninstall           # removes program, services and system files, keeps your data
sudo nuxivactl uninstall --purge   # also deletes data, keys and service accounts
```

If `nuxivactl` is not available:

```bash
curl -fsSL https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh | sudo bash -s -- --uninstall
```

Ollama, Docker and system packages stay installed, because other programs may use them.

### First boot

1. Open `http://<host>/` on any device in the local network. The display shows installation progress and becomes the assistant once ready; no reboot is required.
2. Complete the optional first-run wizard at `http://<host>/setup`: language, network, components, AI engine (local, remote or cloud), assistant name, microphone and voice. Installation choices are persisted atomically and survive power loss.
3. Open the admin desktop at `https://<host>:8080/` and sign in with a Linux administrator account.

---

## 7. Operations

### Command line

```bash
nuxivactl status          # phase, progress and step status
nuxivactl background      # queued background downloads
nuxivactl logs [source]   # install, supervisor, core, ollama, voice, vision, ear
nuxivactl setup-code      # pairing code for the first-run wizard
nuxivactl version         # installed revision
sudo nuxivactl update     # install the latest revision that passed CI
sudo nuxivactl force-upgrade [branch]
sudo nuxivactl repair     # repair a damaged installation
sudo nuxivactl uninstall  # remove Nuxiva (add --purge to delete data)
```

### Updates and recovery

The updater (`installer_wizard/backend/updater.py`) installs a revision only after its CI checks have succeeded. A revision that fails to start is marked as bad and `nuxiva-rollback.service` restores the last known good revision. If the system cannot start at all, a safe-mode page and a repair script are served instead.

### Network ports

| Port | Service |
| :---: | :--- |
| 80 | Display, kiosk, setup wizard, chat (public application, no `/admin`) |
| 8080 | Admin desktop, REST API, MCP server (`/mcp`), always over automatic HTTPS; private networks and VPNs only |
| 443 | Public application over HTTPS with the locally generated certificate |
| 8443 | Core API (internal) |
| 11434 | Ollama, bound to loopback |

### Services and paths

systemd units are defined in `scripts/os/systemd/` (supervisor, core, sandbox, netguard, agency, ear, vision, voice, rollback).

| Path | Content |
| :--- | :--- |
| `/opt/Nuxiva` | Application code |
| `/etc/nuxiva/nuxiva.env` | Configuration (`NUXIVA_*` variables) |
| `/etc/nuxiva/` | Keys, certificates and encrypted vault |
| `/var/lib/nuxiva/` | Application state |
| `/var/log/nuxiva/` | Installation and audit logs |

---

## 8. Configuration

Configuration is stored as `NUXIVA_*` variables in `/etc/nuxiva/nuxiva.env` and is editable from the admin desktop (Control panel → System settings). Every module declares its own settings in its `feature.json`, so new options appear in the interface automatically.

Common settings:

| Variable | Purpose |
| :--- | :--- |
| `NUXIVA_UI_LANG` | Interface language (`en`, `it`, `fr`, `es`) |
| `NUXIVA_OLLAMA_URL` | Use a remote Ollama node instead of the local one |
| `NUXIVA_ALLOWED_HOSTS` | Extra host names accepted by the origin guard |
| `NUXIVA_PUBLIC_PORT`, `NUXIVA_ADMIN_PORT` | Override the default ports |

Cloud model providers are added from the **Brain** application. They are optional, are mixed into the same priority list as local models, and can be restricted per task through privacy profiles.

---

## 9. Extending Nuxiva

An agent is a folder in `installer_wizard/agenti/<category>/<id>/`, or in `/var/lib/nuxiva/agenti/<category>/<id>/` for locally installed ones. The supervisor discovers it by itself; `python -m agenti nuovo` creates the full skeleton. The structure is described in [installer_wizard/agenti/README.md](installer_wizard/agenti/README.md).

Widgets follow the same pattern in `installer_wizard/agenti/<…>/<agent>/widget/<id>/` (`widget.json`, `widget.js`, `widget.css`, `language/`). The supervisor discovers modules and widgets at start-up; tools are made available to the agent, to the specialist team and to external MCP clients without further wiring.

External MCP servers can be connected as tool sources, and Nuxiva exposes its own tools, resources and prompts as an MCP server on port 8080 (see `installer_wizard/MCP.md`).

---

## 10. Engineering standards

| Area | Standard |
| :--- | :--- |
| Architecture | Clean Architecture, separation of concerns, feature-based colocation, files kept small and single-purpose |
| Python | Python 3.11+, typed FastAPI services, syntax and `pyflakes` checks on every push |
| Rust | Edition 2024, `unsafe_code` forbidden workspace-wide, Clippy `all` denied, `rustfmt` enforced |
| Web | React and TypeScript, strict CSP, full i18n with no hardcoded strings, responsive layouts |
| Error handling | Exceptions handled at I/O, network and storage boundaries; global handlers; errors are never silently discarded |
| Testing | Unit and API tests for the supervisor, Core and sandbox; native parity tests; Rust tests; firewall rules on real `nftables`; web client tests |
| CI | `.github/workflows/ci.yml` runs all checks on every push; dedicated workflows build the web bundle and the Windows assistant |

---

## 11. Project

- **Website:** [nunziotech.com](https://nunziotech.com/)
- **Community:** [GitHub Discussions](https://github.com/AprileNunzio/Nuxiva/discussions) · [Good First Issues](https://github.com/AprileNunzio/Nuxiva/labels/good%20first%20issue)
- **Contributing:** see [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md).
- **Security:** see [SECURITY.md](SECURITY.md) or report privately via *Security → Report a vulnerability*.
- **Third-party software:** see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- **License:** [Nuxiva Personal and Commercial License 1.0](LICENSE) (**free for personal home use**). Earlier revisions distributed under MIT remain covered by [LICENSE-MIT-LEGACY](LICENSE-MIT-LEGACY).

### Contributors

<a href="https://github.com/AprileNunzio/Nuxiva/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=AprileNunzio/Nuxiva" alt="Nuxiva contributors" />
</a>

### Star History

If Nuxiva is useful to you, consider giving it a ⭐ on GitHub to help others discover the project!

<a href="https://www.star-history.com/#AprileNunzio/Nuxiva&Date">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=AprileNunzio/Nuxiva&type=Date&theme=dark" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=AprileNunzio/Nuxiva&type=Date" />
   <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=AprileNunzio/Nuxiva&type=Date" />
 </picture>
</a>

### Support the project

If Nuxiva is useful to you, you can support its development:

<p align="center">
  <a href="https://www.paypal.com/paypalme/NunzioAprile">
    <img src="https://img.shields.io/badge/Donate-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Donate with PayPal">
  </a>
</p>

---

<sub>**Trademark & Independence Notice:** Nuxiva is an independent software project created by NunzioTech. It implies no affiliation with, sponsorship by, or endorsement from any film, entertainment or media company or brand. All third-party product names and trademarks remain the property of their respective owners.</sub>
