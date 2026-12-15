**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/concepts/kinematics-and-servoing.md) · [🇫🇷 Français](../../fr/concepts/kinematics-and-servoing.md) · [🇪🇸 Español](../../es/concepts/kinematics-and-servoing.md)

# Universal Kinematics & Closed-Loop Visual Servoing

## 1. In Simple Words (For Everyone)
How does a robot know *how much to bend its shoulder, elbow, and wrist* to touch a bottle at a specific spot?
- **Forward Kinematics** asks: *"If I bend my joints by these angles, where does my hand end up?"*
- **Inverse Kinematics (IK)** asks the opposite: *"My hand needs to reach that bottle — what angles should my joints bend to?"*
- **Visual Servoing** means keeping your eyes open while moving: open the fridge, *look* to make sure the bottle is really there, pick it up, and close the door!

## 2. Closed-Loop Execution Flow
```mermaid
flowchart LR
  P["1. Perceive (Webcam / VLM / Hand-Eye)"] --> IK["2. Plan (Universal IK + Door Arc)"]
  IK --> SG["3. Validate (SafetyGuard + E-Stop)"]
  SG --> HAL["4. Actuate (e.DO / ROS / Serial / HTTP / Sim)"]
  HAL --> V["5. Verify (Item present? Grasp OK?)"]
  V -->|Missing| Close["Close door & report by voice"]
```

## 3. Technical & Scientific Specification
- **Forward Kinematics (`universal_ik.forward_kinematics`)**: chains Rodrigues rotation matrices `R(a_i, q_i)` and URDF link offsets `o_i` for any N-DOF serial manipulator.
- **Inverse Kinematics (`universal_ik.solve_ik`)**: multi-start **3×3 Damped Least Squares (Levenberg-Marquardt)**:
  `Δq = Jᵀ (J Jᵀ + λ² I₃)⁻¹ e`, with joint-limit clamping `q_i ∈ [lower_i, upper_i]` and elbow-up / elbow-down multi-start fallback (`tol_m = 0.002 m`).
- **Hinged Door Arcs (`build_door_arc_waypoints`)**: parameterizes handle motion around hinge `(c_x, c_y)` at constant radius `r = ‖h - c‖` across sweep angle `θ`, preventing lateral wrench on fridge/cabinet hinges.
