**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/concepts/polyglot-robotics-stack.md) · [🇫🇷 Français](../../fr/concepts/polyglot-robotics-stack.md) · [🇪🇸 Español](../../es/concepts/polyglot-robotics-stack.md)

# Polyglot Robotics Stack (Rust · C/C++ · Python · TypeScript)

## 1. In Simple Words (For Everyone)
A Formula 1 car does not use the same metal for its tires, its engine, and its steering wheel.
Nuxiva uses **the world's best programming language for each job**:
- **Rust** for ultra-fast, crash-proof real-time math (hands, gestures, safety core).
- **C / C++** for tiny microcontrollers (ESP32 voice/sensor nodes).
- **Python** for AI, Ollama/Gemma 4, ROS 1/2, and rapid robotics skills.
- **TypeScript & React** for the smooth WebOS control console.

## 2. Language Responsibilities
| Layer | Language | Workspace Location | Why This Language? |
|---|---|---|---|
| Real-time core & hand intelligence | **Rust** | `native/`, `senses/vision/gesture/algorithms/` | Zero GC pauses, `#![forbid(unsafe_code)]`, memory safety, PyO3 bridge |
| Embedded MCU firmware | **C / C++** | `esp32_firmware/` | Direct hardware timers, I2S audio, low-power sleep on ESP32 |
| AI, VLM, IK & ROS orchestration | **Python 3.11+** | `installer_wizard/`, `client_satellite/` | Unmatched AI/robotics ecosystem, fast iteration, clean HAL |
| Control Console & WebOS | **TypeScript / React** | `client_web/` | Strict typing, container-query responsive UI, 4-language i18n |

## 3. Technical & Scientific Specification
- **Rust Workspace Lints (`native/Cargo.toml`)**: `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `indexing_slicing = "deny"`, `arithmetic_side_effects = "deny"` — eliminating whole classes of runtime crashes in robotic control loops.
- **PyO3 Native Bridge**: Python invokes compiled Rust algorithms (`RustHandIntelligence`) with zero-copy overhead and deterministic fallback if a wheel is absent.
