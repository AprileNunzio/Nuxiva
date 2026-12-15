[🇬🇧 English](../../en/concepts/polyglot-robotics-stack.md) · [🇮🇹 Italiano](../../it/concepts/polyglot-robotics-stack.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/concepts/polyglot-robotics-stack.md)

# Pile Polyglotte pour la Robotique (Rust · C/C++ · Python · TypeScript)

## 1. En termes simples (pour tous)
Nuxiva choisit **le meilleur langage pour chaque couche** : **Rust** pour le temps réel sans crash, **C/C++** pour les microcontrôleurs ESP32, **Python** pour l'IA (Gemma 4) et ROS, et **TypeScript/React** pour la console WebOS.

## 2. Répartition
| Couche | Langage | Répertoire | Raison |
|---|---|---|---|
| Temps réel & mains | **Rust** | `native/` | Zéro GC, `#![forbid(unsafe_code)]`, pont PyO3 |
| Microcontrôleurs | **C / C++** | `esp32_firmware/` | Latence matérielle, I2S, basse consommation |
| IA, IK & ROS | **Python** | `installer_wizard/` | Écosystème IA/robotique, HAL universel |
| Interface WebOS | **TypeScript** | `client_web/` | Typage strict, container-queries, 4 langues |

## 3. Spécification technique et scientifique
- Règles Rust strictes dans `native/Cargo.toml` (`forbid(unsafe_code)`, `deny(unwrap_used, panic)`).
