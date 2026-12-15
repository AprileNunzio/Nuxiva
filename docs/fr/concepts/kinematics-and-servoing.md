[🇬🇧 English](../../en/concepts/kinematics-and-servoing.md) · [🇮🇹 Italiano](../../it/concepts/kinematics-and-servoing.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/concepts/kinematics-and-servoing.md)

# Cinématique Universelle et Asservissement Visuel

## 1. En termes simples (pour tous)
La **cinématique inverse (IK)** calcule automatiquement l'angle de chaque articulation pour atteindre un objet en 3D. L'**asservissement visuel** garde la caméra active à chaque étape pour vérifier que l'objet est bien présent avant de le saisir.

## 2. Boucle fermée
`Percevoir (Webcam/VLM) → Planifier (IK + Arc porte) → Valider (SafetyGuard) → Actionner (HAL) → Vérifier`

## 3. Spécification technique et scientifique
- Solveur **Levenberg-Marquardt 3×3** multi-start (`universal_ik.py`) : `Δq = Jᵀ (J Jᵀ + λ² I₃)⁻¹ e`, précision `tol_m = 0.002 m`, compatible de 3 à 7 DOF.
- Trajectoires circulaires de porte (`build_door_arc_waypoints`) à rayon constant autour de la charnière.
