[🇬🇧 English](../../en/adr/0001-polyglot-rust-python.md) · [🇮🇹 Italiano](../../it/adr/0001-polyglot-rust-python.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/adr/0001-polyglot-rust-python.md)

# ADR-0001 : Cœur Temps Réel Rust + Orchestration IA Python

- **Statut** : Accepté · **Date** : 2026-12-15

## 1. En termes simples
**Rust** garantit le temps réel sans crash, **C/C++** pilote l'ESP32 et **Python** orchestre l'IA et ROS.

## 2. Décision
Workspace Rust strict (`native/`, `#![forbid(unsafe_code)]`) relié à Python par PyO3.
