[🇬🇧 English](../en/README.md) · [🇮🇹 Italiano](../it/README.md) · [🇫🇷 Français](../fr/README.md) · **[🇪🇸 Español]**

# Nuxiva — Meta-OS Cognitivo Distribuido y Framework Robótico (Español)

> **¿Qué es Nuxiva técnicamente?** Nuxiva es un **Meta-OS Cognitivo Distribuido y Framework Robótico Políglota Zero-Trust** (Rust · C/C++ · Python · TypeScript). Al igual que ROS, opera sobre Linux, Windows, Android y ESP32 unificando **Middleware Mesh Zero-Trust**, **Framework Robótico e IA** y **WebOS Control Plane**.

> **De un niño a un científico en robótica**: cada página comienza con una explicación sencilla, sigue con una guía práctica lista para copiar y termina con la especificación científica y técnica completa.

## 1. Tutoriales (Aprender haciendo)
- [Inicio rápido en 5 minutos](tutorials/quickstart.md) — Instala el Cerebro (Ollama/Gemma 4) y conecta tu primer nodo.
- [Tu primer brazo robótico («Ferro Vecchio»)](tutorials/first-robot-arm.md) — Raspberry Pi + Webcam USB + Comau e.DO buscando una bebida en la nevera.

## 2. Guías prácticas (How-To)
- [Integrar cualquier robot (económico o empresarial)](guides/integrate-any-robot.md) — URDF + Comau e.DO, ROS1/ROS2, Serial G-code/ESP32, HTTP REST o Simulador.
- [Visión 3D, Hand-Eye y Enseñanza de Escena](guides/vision-hand-eye-scene.md) — Calibrar webcam USB, detectar objetos con Gemma 4 Vision y enseñar tiradores.
- [Crear y firmar paquetes de algoritmos `.nxpkg`](guides/build-nxpkg-algorithm.md) — Desarrollar, probar en sandbox, firmar y cambiar algoritmos en caliente.
- [Desplegar Mesh P2P, Periféricos USB y Signos Vitales](guides/deploy-mesh-and-vitals.md) — Autodetección Zigbee/Bluetooth/Webcam, batería, temperatura, humedad y reflejos.

## 3. Conceptos (Arquitectura y Teoría)
- [Arquitectura Anatómica del OS](concepts/anatomical-architecture.md) — Sentidos, Mente, Reflejos, Acción, Cuerpo, Hábitat y Sistema Inmune.
- [Pila Políglota para Robótica](concepts/polyglot-robotics-stack.md) — Por qué Nuxiva combina Rust, C/C++, Python y TypeScript.
- [Seguridad Determinista y Zero-Trust](concepts/safety-and-zero-trust.md) — SafetyGuard URDF, E-Stop persistente, Ledger Ed25519 y DNS Shield.
- [Cinemática Universal y Servocontrol Visual](concepts/kinematics-and-servoing.md) — IK Levenberg-Marquardt 3×3, arcos de puerta y verificación en lazo cerrado.

## 4. Referencia Técnica (Especificaciones y Contratos)
- [Referencia API REST (`/api/v5/mesh/*`)](reference/rest-api.md) — Endpoints, cargas JSON y códigos HTTP.
- [URDF, `embodiment.toml` y Controladores HAL](reference/urdf-and-embodiment.md) — Esquema formal y configuración de drivers.
- [Matriz de Hardware, Puertos y HTTPS](reference/hardware-and-ports.md) — PC, Windows, Raspberry Pi, ESP32, Android/TV, Robots y cortafuegos TLS.
- [Clientes MCP, WebOS, Conectores y CI](reference/mcp-webos-and-ci.md) — MCP para Claude/Cursor/VS Code, WebOS, puentes de software y canales `main`/`beta`.

## 5. Architecture Decision Records (ADR)
- [ADR-0001: Núcleo en Tiempo Real Rust + Orquestación IA Python](adr/0001-polyglot-rust-python.md)
- [ADR-0002: Ledger Mesh Zero-Trust con Cadena de Hash Ed25519](adr/0002-zero-trust-mesh-ledger.md)
- [ADR-0003: Extension Points, Provider Chains and External Repositories](adr/0003-extension-points-and-provider-chains.md)
