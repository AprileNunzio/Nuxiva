[🇬🇧 English](../../en/concepts/polyglot-robotics-stack.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/concepts/polyglot-robotics-stack.md) · [🇪🇸 Español](../../es/concepts/polyglot-robotics-stack.md)

# Stack Poliglotta per la Robotica (Rust · C/C++ · Python · TypeScript)

## 1. Spiegato semplice (per tutti)
Un'auto da Formula 1 non usa lo stesso materiale per le gomme, il motore e il volante.
Nuxiva usa **il miglior linguaggio di programmazione al mondo per ogni compito**:
- **Rust** per i calcoli real-time ultraveloci e a prova di crash (mani/dita, gesture, safety).
- **C / C++** per i microcontrollori minuscoli (nodi ESP32).
- **Python** per l'AI, Ollama/Gemma 4, ROS 1/2 e le skill robotiche.
- **TypeScript e React** per la console grafica WebOS.

## 2. Responsabilità per linguaggio
| Livello | Linguaggio | Cartella | Perché questo linguaggio? |
|---|---|---|---|
| Core real-time & intelligenza mani | **Rust** | `native/`, `senses/vision/gesture/algorithms/` | Zero pause GC, `#![forbid(unsafe_code)]`, sicurezza memoria, bridge PyO3 |
| Firmware microcontrollori | **C / C++** | `esp32_firmware/` | Timer hardware diretti, audio I2S, risparmio energetico ESP32 |
| AI, VLM, IK & orchestrazione ROS | **Python 3.11+** | `installer_wizard/`, `client_satellite/` | Miglior ecosistema AI/robotica, prototipazione rapida, HAL pulito |
| Console WebOS | **TypeScript / React** | `client_web/` | Tipizzazione rigorosa, layout container-query, i18n in 4 lingue |

## 3. Specifica tecnica e scientifica
- **Lint Rust (`native/Cargo.toml`)**: divieto assoluto di `unsafe`, `unwrap`, `expect`, `panic`, slicing non verificato e overflow aritmetico.
- **Bridge PyO3**: Python invoca direttamente il motore Rust (`RustHandIntelligence`) con fallback deterministico garantito.
