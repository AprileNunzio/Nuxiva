**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/adr/0001-polyglot-rust-python.md) · [🇫🇷 Français](../../fr/adr/0001-polyglot-rust-python.md) · [🇪🇸 Español](../../es/adr/0001-polyglot-rust-python.md)

# ADR-0001: Polyglot Rust Real-Time Core + Python AI Orchestration

- **Status**: Accepted · **Date**: 2026-12-15

## 1. In Simple Words (For Everyone)
We use **Rust** where a robot must react fast and never crash, **C/C++** on tiny chips, and **Python** where AI models think and plan.

## 2. Decision & Consequences
- **Context**: Robotics requires deterministic, zero-GC safety and perception alongside rapid LLM/VLM/ROS iteration.
- **Decision**: Maintain a strict Rust workspace (`native/`, `#![forbid(unsafe_code)]`, `deny(unwrap_used, panic)`) exposed to Python via PyO3, with pure-Python HAL/IK/orchestration and C/C++ ESP32 firmware.
- **Consequences**: Strongest safety guarantees in the real-time loop, instant contributor onboarding in Python, and zero vendor lock-in.
