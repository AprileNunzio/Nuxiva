[🇬🇧 English](../en/README.md) · [🇮🇹 Italiano](../it/README.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../es/README.md)

# Nuxiva — Méta-OS Cognitif Distribué & Framework Robotique (Français)

> **Qu'est-ce que Nuxiva techniquement ?** Nuxiva est un **Méta-OS Cognitif Distribué et Framework Robotique Polyglotte Zero-Trust** (Rust · C/C++ · Python · TypeScript). Comme ROS, il s'exécute au-dessus de Linux, Windows, Android et ESP32 en unifiant **Middleware Mesh Zero-Trust**, **Framework Robotique & IA** et **WebOS Control Plane**.

> **D'un enfant à un chercheur en robotique** : chaque page commence par une explication simple, poursuit avec un guide pratique prêt à copier-coller et termine par la spécification scientifique complète.

## 1. Tutoriels (Apprendre par la pratique)
- [Démarrage rapide en 5 minutes](tutorials/quickstart.md) — Installez le Cerveau (Ollama/Gemma 4) et connectez votre premier nœud.
- [Votre premier bras robotique (« Ferro Vecchio »)](tutorials/first-robot-arm.md) — Raspberry Pi + Webcam USB + Comau e.DO allant chercher une boisson au frigo.

## 2. Guides pratiques (How-To)
- [Intégrer n'importe quel robot (loisir ou entreprise)](guides/integrate-any-robot.md) — URDF + Comau e.DO, ROS1/ROS2, Serial G-code/ESP32, HTTP REST ou Simulateur.
- [Vision 3D, Hand-Eye et Apprentissage de Scène](guides/vision-hand-eye-scene.md) — Calibrer une webcam USB, localiser via Gemma 4 Vision et enseigner une poignée.
- [Créer et signer des paquets d'algorithmes `.nxpkg`](guides/build-nxpkg-algorithm.md) — Écrire, tester en bac à sable, signer et charger à chaud.
- [Déployer le Mesh P2P, Périphériques USB et Signes Vitaux](guides/deploy-mesh-and-vitals.md) — Détection auto Zigbee/Bluetooth/Webcam, batterie, température, humidité et réflexes.

## 3. Concepts (Architecture et Théorie)
- [Architecture Anatomique de l'OS](concepts/anatomical-architecture.md) — Sens, Esprit, Réflexes, Action, Corps, Habitat et Système Immunitaire.
- [Pile Polyglotte pour la Robotique](concepts/polyglot-robotics-stack.md) — Pourquoi Nuxiva combine Rust, C/C++, Python et TypeScript.
- [Sécurité Déterministe et Zero-Trust](concepts/safety-and-zero-trust.md) — SafetyGuard URDF, E-Stop persistant, Ledger Ed25519 et DNS Shield.
- [Cinématique Universelle et Asservissement Visuel](concepts/kinematics-and-servoing.md) — IK Levenberg-Marquardt 3×3, arcs d'ouverture de porte et boucle fermée.

## 4. Référence Technique (Spécifications et Contrats)
- [Référence API REST (`/api/v5/mesh/*`)](reference/rest-api.md) — Points de terminaison, JSON et codes HTTP.
- [URDF, `embodiment.toml` et Pilotes HAL](reference/urdf-and-embodiment.md) — Schéma formel et configuration des pilotes.
- [Matrice Matérielle, Ports et HTTPS](reference/hardware-and-ports.md) — PC, Windows, Raspberry Pi, ESP32, Android/TV, Robots et pare-feu TLS.
- [Clients MCP, WebOS, Connecteurs et CI](reference/mcp-webos-and-ci.md) — MCP Claude/Cursor/VS Code, WebOS, ponts logiciels et canaux `main`/`beta`.

## 5. Architecture Decision Records (ADR)
- [ADR-0001 : Cœur Temps Réel Rust + Orchestration IA Python](adr/0001-polyglot-rust-python.md)
- [ADR-0002 : Ledger Mesh Zero-Trust chaîné par Ed25519](adr/0002-zero-trust-mesh-ledger.md)
- [ADR-0003: Extension Points, Provider Chains and External Repositories](adr/0003-extension-points-and-provider-chains.md)
