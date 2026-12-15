[🇬🇧 English](../../en/adr/0001-polyglot-rust-python.md) · [🇮🇹 Italiano](../../it/adr/0001-polyglot-rust-python.md) · [🇫🇷 Français](../../fr/adr/0001-polyglot-rust-python.md) · **[🇪🇸 Español]**

# ADR-0001: Núcleo en Tiempo Real Rust + Orquestación IA Python

- **Estado**: Aceptado · **Fecha**: 2026-12-15

## 1. En palabras simples
**Rust** garantiza tiempo real sin fallos, **C/C++** controla ESP32 y **Python** orquesta IA y ROS.

## 2. Decisión
Workspace Rust estricto (`native/`, `#![forbid(unsafe_code)]`) conectado a Python mediante PyO3.
