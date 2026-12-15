[🇬🇧 English](../../en/concepts/kinematics-and-servoing.md) · [🇮🇹 Italiano](../../it/concepts/kinematics-and-servoing.md) · [🇫🇷 Français](../../fr/concepts/kinematics-and-servoing.md) · **[🇪🇸 Español]**

# Cinemática Universal y Servocontrol Visual

## 1. En palabras simples (para todos)
La **cinemática inversa (IK)** calcula cuánto girar cada articulación para llegar a un objeto en 3D. El **servocontrol visual** mantiene la cámara atenta en cada fase para confirmar que el objeto existe antes de agarrarlo.

## 2. Bucle cerrado
`Percibir (Webcam/VLM) → Planificar (IK + Arco puerta) → Validar (SafetyGuard) → Actuar (HAL) → Verificar`

## 3. Especificación técnica y científica
- Solver **Levenberg-Marquardt 3×3** multi-start (`universal_ik.py`): `Δq = Jᵀ (J Jᵀ + λ² I₃)⁻¹ e`, tolerancia `tol_m = 0.002 m`, válido de 3 a 7 DOF.
- Arcos de puerta (`build_door_arc_waypoints`) a radio constante sobre la bisagra.
