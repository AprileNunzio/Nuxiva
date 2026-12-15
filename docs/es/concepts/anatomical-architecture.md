[🇬🇧 English](../../en/concepts/anatomical-architecture.md) · [🇮🇹 Italiano](../../it/concepts/anatomical-architecture.md) · [🇫🇷 Français](../../fr/concepts/anatomical-architecture.md) · **[🇪🇸 Español]**

# Arquitectura Anatómica del OS

## 1. En palabras simples (para todos)
**Nuxiva está organizado como un ser vivo**: **Sentidos** (cámaras, micrófonos, batería/temperatura), **Mente** (Cerebro Gemma 4, memoria), **Reflejos** (seguridad instantánea E-Stop), **Acción** (brazos robóticos, voz), **Cuerpo** (URDF), **Hábitat** (casa/mesh) y **Sistema Inmune** (Zero-Trust, Ed25519, DNS Shield).

## 2. Arquitectura visual
```mermaid
flowchart TB
  Senses["Sentidos"] --> Reflexes["Reflejos (Seguridad Rust / E-Stop)"]
  Senses --> Mind["Mente (Cerebro LLM)"]
  Mind --> Action["Acción (IK + HAL Robot)"]
  Reflexes --> Action
```

## 3. Especificación técnica y científica
- Contratos I/O validados en CI (`test_anatomy_platform.py`) y algoritmos `.nxpkg` intercambiables en caliente.
- Reflejos deterministas locales en el nodo edge incluso sin conexión al servidor Cerebro.
