[🇬🇧 English](../../en/concepts/kinematics-and-servoing.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/concepts/kinematics-and-servoing.md) · [🇪🇸 Español](../../es/concepts/kinematics-and-servoing.md)

# Cinematica Universale e Visual Servoing a Ciclo Chiuso

## 1. Spiegato semplice (per tutti)
Come fa un robot a capire *quanto piegare spalla, gomito e polso* per toccare una bottiglia in un punto preciso?
- La **Cinematica Diretta** chiede: *"Se piego i giunti di questi angoli, dove finisce la mano?"*
- La **Cinematica Inversa (IK)** fa l'opposto: *"La mano deve arrivare a quella bottiglia: di quanto devo piegare ogni giunto?"*
- Il **Visual Servoing** significa tenere gli occhi aperti mentre ti muovi: apri il frigo, *guardi* se la bottiglia c'è davvero, la prendi e richiudi!

## 2. Flusso di esecuzione a ciclo chiuso
```mermaid
flowchart LR
  P["1. Percepisci (Webcam / VLM / Hand-Eye)"] --> IK["2. Pianifica (IK Universale + Arco Porta)"]
  IK --> SG["3. Valida (SafetyGuard + E-Stop)"]
  SG --> HAL["4. Attua (e.DO / ROS / Serial / HTTP / Sim)"]
  HAL --> V["5. Verifica (Oggetto presente?)"]
  V -->|Assente| Close["Richiudi sportello e avvisa a voce"]
```

## 3. Specifica tecnica e scientifica
- **Cinematica Diretta (`universal_ik.forward_kinematics`)**: concatena matrici di rotazione di Rodrigues `R(a_i, q_i)` e offset URDF `o_i` per qualsiasi manipolatore seriale a N assi.
- **Cinematica Inversa (`universal_ik.solve_ik`)**: **Levenberg-Marquardt 3×3 (Damped Least Squares)** multi-start:
  `Δq = Jᵀ (J Jᵀ + λ² I₃)⁻¹ e`, con clamping ai limiti URDF `q_i ∈ [lower_i, upper_i]` e doppia configurazione gomito alto/basso (`tol_m = 0.002 m`).
- **Archi sportello (`build_door_arc_waypoints`)**: genera waypoint circolari attorno alla cerniera `(c_x, c_y)` a raggio costante `r = ‖h - c‖`, evitando sforzi laterali sulle cerniere.
