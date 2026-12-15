**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/tutorials/first-robot-arm.md) · [🇫🇷 Français](../../fr/tutorials/first-robot-arm.md) · [🇪🇸 Español](../../es/tutorials/first-robot-arm.md)

# Your First Robot Arm ("Ferro Vecchio")

## 1. In Simple Words (For Everyone)
Imagine having a friendly robotic arm in your kitchen named **"Ferro Vecchio"** next to the fridge, with a little USB webcam acting as its eyes.
From your living room you simply say: *"Tell Ferro Vecchio to grab me a cold drink from the fridge."*
1. The **Brain** (your i7 PC with Gemma 4) understands your voice and knows Ferro Vecchio lives in the kitchen.
2. The **Raspberry Pi** connected to the robot checks that the area is safe, opens the fridge door gently along its hinge arc, looks inside with the webcam, picks up the drink, hands it to you, and closes the door!
3. If there is no drink inside, it closes the fridge and tells you out loud.

## 2. Practical Guide (End-to-End Setup)
```mermaid
flowchart LR
  Voice["Voice in any room"] --> Brain["Server PC (i7 + 16GB GPU + Ollama Gemma 4)"]
  Brain -->|Signed Mesh Task| RPi["Raspberry Pi (Wi-Fi + USB Webcam)"]
  RPi -->|Ethernet ROSBridge :9090| Edo["Comau e.DO ('Ferro Vecchio')"]
```

### Step 1 — Name & Configure the Node (No need to rename the OS hostname!)
In **Control Panel → Network → Raspberry Node → Role, Hardware & Pinout**:
- **Voice Name (`display_name`)**: `Ferro Vecchio` (Aliases: `il braccio`, `edo`)
- **Embodiment**: `comau_edo` · **Driver**: `comau_edo` · **Host**: `192.168.12.1` · **Port**: `9090`
- **Room**: `kitchen` · **Nearby objects**: `fridge`

### Step 2 — Run Autocalibration (`hand_eye` + `joints_homing`)
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/calibrate \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"mode":"hand_eye"}'
```

### Step 3 — Teach the Fridge Handle & Hinge Arc Once
```bash
curl -k -X PUT https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/scene/frigo \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"handle_xyz":[0.36,-0.16,0.42],"hinge_xy":[0.36,-0.46],"open_angle_deg":65,"interior_xyz":[0.40,0.0,0.36],"deliver_xyz":[0.30,0.22,0.35]}'
```

### Step 4 — Test Safely in Digital-Twin Mode (`dry_run: true`), then Go Live (`dry_run: false`)
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/execute \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"action":"fetch_item","item":"birra","source":"frigo","dry_run":true,"speed_pct":25}'
```

## 3. Technical & Scientific Specification
- **Voice Resolution**: `MeshStateLedger.resolve_node("Ferro Vecchio", required_scope="actuators.bounded")` matches by ID, `display_name`, or `aliases`.
- **Kinematics**: `universal_ik.solve_ik` solves 6-DOF inverse kinematics on `embodiment/comau_edo/edo.urdf` using multi-start 3×3 Levenberg-Marquardt (`tol_m=0.002`).
- **Safety Interlocks**: Every joint waypoint is validated by `SafetyGuard` (URDF position/velocity/torque limits + persistent E-Stop) and `node_vitals` reflexes (`block_heavy_tasks` on battery ≤ 15% or temp ≥ 80 °C).
