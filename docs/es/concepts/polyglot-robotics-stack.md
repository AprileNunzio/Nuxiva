[🇬🇧 English](../../en/concepts/polyglot-robotics-stack.md) · [🇮🇹 Italiano](../../it/concepts/polyglot-robotics-stack.md) · [🇫🇷 Français](../../fr/concepts/polyglot-robotics-stack.md) · **[🇪🇸 Español]**

# Pila Políglota para Robótica (Rust · C/C++ · Python · TypeScript)

## 1. En palabras simples (para todos)
Nuxiva usa **el mejor lenguaje del mundo para cada tarea**: **Rust** para tiempo real sin fallos, **C/C++** para microcontroladores ESP32, **Python** para IA (Gemma 4) y ROS, y **TypeScript/React** para la consola WebOS.

## 2. Responsabilidades
| Capa | Lenguaje | Ubicación | Motivo |
|---|---|---|---|
| Tiempo real y manos | **Rust** | `native/` | Cero pausas GC, `#![forbid(unsafe_code)]`, puente PyO3 |
| Microcontroladores | **C / C++** | `esp32_firmware/` | Control hardware directo, audio I2S |
| IA, IK y ROS | **Python** | `installer_wizard/` | Ecosistema IA/robótica, HAL universal |
| Consola WebOS | **TypeScript** | `client_web/` | Tipado estricto, container-queries, 4 idiomas |

## 3. Especificación técnica y científica
- Reglas estrictas de Rust en `native/Cargo.toml` (`forbid(unsafe_code)`, `deny(unwrap_used, panic)`).
