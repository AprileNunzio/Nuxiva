**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/concepts/safety-and-zero-trust.md) · [🇫🇷 Français](../../fr/concepts/safety-and-zero-trust.md) · [🇪🇸 Español](../../es/concepts/safety-and-zero-trust.md)

# Deterministic Safety & Zero-Trust Architecture

## 1. In Simple Words (For Everyone)
An AI model can sometimes make a silly mistake — like asking a robot arm to bend backwards or move too fast!
In Nuxiva, **the AI never touches the motors directly**. Every single command passes through a strict **Safety Guard** (like a physical guardrail) and a big red **Emergency Stop (E-Stop)** that works even if the power flickers or the AI crashes.

## 2. Four Layers of Protection
1. **URDF SafetyGuard (`embodiment_safety.py`)**: Checks every joint angle `[lower, upper]`, velocity `rad/s`, and torque `Nm` before any driver transmits a byte.
2. **Persistent E-Stop**: Once triggered, stored on disk — no software command can move the robot until an authorized operator explicitly resets it.
3. **Interoceptive Reflexes (`node_vitals.py`)**: Automatically blocks heavy tasks if battery ≤ 15% (discharging) or thermal sensors ≥ 80 °C.
4. **Zero-Trust Mesh & DNS Shield**: Every node authenticates with Ed25519 keys, actions require scoped permissions (`actuators.bounded`), and DNS traffic is filtered against CERT Polska phishing lists.

## 3. Technical & Scientific Specification
- **Invariant**: `∀ command c: actuate(c) ⇒ ¬estop_active ∧ (lower_i ≤ q_i ≤ upper_i) ∧ (|q̇_i| ≤ v_max) ∧ (|τ_i| ≤ τ_max) ∧ ¬reflex.block_heavy_tasks`.
- **Auditability**: Every enrollment, revocation, calibration, safety violation, and task execution is appended to the SHA-256 hash-chained `MeshStateLedger`.
