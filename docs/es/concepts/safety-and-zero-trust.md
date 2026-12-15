[🇬🇧 English](../../en/concepts/safety-and-zero-trust.md) · [🇮🇹 Italiano](../../it/concepts/safety-and-zero-trust.md) · [🇫🇷 Français](../../fr/concepts/safety-and-zero-trust.md) · **[🇪🇸 Español]**

# Seguridad Determinista y Arquitectura Zero-Trust

## 1. En palabras simples (para todos)
En Nuxiva, **la IA nunca controla los motores directamente**. Cada orden pasa por un **SafetyGuard** URDF, un **E-Stop persistente** y reflejos vitales (batería/temperatura).

## 2. Cuatro capas de protección
1. **SafetyGuard URDF** (`embodiment_safety.py`): límites de posición, velocidad y par.
2. **E-Stop persistente** en disco.
3. **Reflejos vitales** (`node_vitals.py`): bloqueo automático ≤ 15 % batería o ≥ 80 °C.
4. **Mesh Zero-Trust Ed25519 y DNS Shield** (CERT Polska).

## 3. Especificación técnica y científica
- Invariante verificado antes de cada comando y auditado en la cadena SHA-256 `MeshStateLedger`.
