**[🇬🇧 English]** · [🇮🇹 Italiano](../it/README.md) · [🇫🇷 Français](../fr/README.md) · [🇪🇸 Español](../es/README.md)

# Nuxiva — Distributed Cognitive Meta-OS & Robotics Framework (English)

> **What is Nuxiva technically?** Nuxiva is a **Zero-Trust Distributed Cognitive Meta-OS & Polyglot Robotics Framework** (Rust · C/C++ · Python · TypeScript). Like ROS, it is a *Meta-OS* running above Linux, Windows, Android, and ESP32 — unifying **Zero-Trust Mesh Middleware**, an **Embodied Robotics & AI Framework** (URDF IK, multi-robot HAL, 3D Vision, `.nxpkg` sandbox), and a **WebOS Control Plane** in one platform.

> **From a child to a robotics scientist**: every page starts with a simple story, then gives copy-paste steps, and finishes with the full scientific & engineering spec.

## 1. Tutorials (Learn by Doing)
- [5-Minute Quickstart](tutorials/quickstart.md) — Install your Brain (Ollama/Gemma 4) and connect your first node.
- [Your First Robot Arm ("Ferro Vecchio")](tutorials/first-robot-arm.md) — Raspberry Pi + USB Webcam + Comau e.DO fetching a drink from a fridge.

## 2. How-To Guides (Practical Recipes)
- [Integrate Any Robot (Hobby to Enterprise)](guides/integrate-any-robot.md) — URDF + Comau e.DO, ROS1/ROS2, Serial G-code/ESP32, HTTP REST, or Simulator.
- [3D Vision, Hand-Eye & Scene Teaching](guides/vision-hand-eye-scene.md) — Calibrate a USB webcam, localize objects with Gemma 4 Vision, and teach fridge handles.
- [Build & Sign `.nxpkg` Algorithm Packages](guides/build-nxpkg-algorithm.md) — Write, sandbox-test, sign, and hot-swap algorithms.
- [Deploy P2P Mesh, USB Peripherals & Vitals](guides/deploy-mesh-and-vitals.md) — Auto-detect Zigbee/Bluetooth/Webcams, battery/thermal/humidity reflexes.

## 3. Concepts (Architecture & Theory)
- [Anatomical OS Architecture](concepts/anatomical-architecture.md) — Senses, Mind, Reflexes, Action, Embodiment, Habitat, and Immune.
- [Polyglot Robotics Stack](concepts/polyglot-robotics-stack.md) — Why Nuxiva combines Rust, C/C++, Python, and TypeScript.
- [Deterministic Safety & Zero-Trust](concepts/safety-and-zero-trust.md) — URDF SafetyGuard, persistent E-Stop, Ed25519 Ledger, and DNS Shield.
- [Universal Kinematics & Visual Servoing](concepts/kinematics-and-servoing.md) — 3×3 Levenberg-Marquardt IK, door-opening arcs, and closed-loop verification.

## 4. Technical Reference (Specs & Contracts)
- [REST API Reference (`/api/v5/mesh/*`)](reference/rest-api.md) — Exact endpoints, JSON payloads, and status codes.
- [URDF, `embodiment.toml` & HAL Drivers](reference/urdf-and-embodiment.md) — Schema specification and driver configuration.
- [Hardware Matrix, Ports & HTTPS](reference/hardware-and-ports.md) — PC, Windows, Raspberry Pi, ESP32, Android/TV, Robots, and TLS firewall rules.
- [MCP Clients, WebOS, Connectors & CI](reference/mcp-webos-and-ci.md) — Claude/Cursor/VS Code MCP, WebOS apps, software bridges, and `main`/`beta` channels.

## 5. Architecture Decision Records (ADR)
- [ADR-0001: Polyglot Rust Real-Time Core + Python AI Orchestration](adr/0001-polyglot-rust-python.md)
- [ADR-0002: Zero-Trust Ed25519 Hash-Chained Mesh Ledger](adr/0002-zero-trust-mesh-ledger.md)
- [ADR-0003: Extension Points, Provider Chains and External Repositories](adr/0003-extension-points-and-provider-chains.md)
