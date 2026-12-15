[🇬🇧 English](../../en/adr/0001-polyglot-rust-python.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/adr/0001-polyglot-rust-python.md) · [🇪🇸 Español](../../es/adr/0001-polyglot-rust-python.md)

# ADR-0001: Core Real-Time in Rust + Orchestrazione AI in Python

- **Stato**: Accettato · **Data**: 2026-12-15

## 1. Spiegato semplice (per tutti)
Usiamo **Rust** dove il robot deve reagire al millisecondo senza mai andare in crash, **C/C++** sui microcontrollori e **Python** dove l'AI ragiona e pianifica.

## 2. Decisione e conseguenze
- **Contesto**: la robotica richiede determinismo senza pause GC insieme alla velocità di sviluppo dell'ecosistema AI/ROS.
- **Decisione**: workspace Rust rigoroso (`native/`, `#![forbid(unsafe_code)]`, `deny(unwrap_used, panic)`) collegato a Python via PyO3, HAL/IK in Python e firmware ESP32 in C/C++.
- **Conseguenze**: massima sicurezza real-time, facilità di estensione per gli sviluppatori e nessun vendor lock-in.
