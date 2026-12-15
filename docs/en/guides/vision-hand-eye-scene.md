**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/guides/vision-hand-eye-scene.md) · [🇫🇷 Français](../../fr/guides/vision-hand-eye-scene.md) · [🇪🇸 Español](../../es/guides/vision-hand-eye-scene.md)

# 3D Vision, Hand-Eye Calibration & Scene Teaching

## 1. In Simple Words (For Everyone)
When you look at a cup on a table, your brain knows how far to stretch your arm. A webcam only sees a flat 2D picture!
**Hand-Eye Calibration** teaches the robot how pixels on the webcam map to real centimeters on the table.
Then **Gemma 4 Vision** spots the object (*"the bottle is right there!"*), and **Scene Teaching** remembers fixed things like your fridge handle.

## 2. Practical Guide
### Step 1 — Calibrate Camera ↔ Robot (`hand_eye`)
Send at least 3 correspondence points (`pixel [u, v]` ↔ `robot_m [x, y, z]`):
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/<node_id>/calibrate \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"mode":"hand_eye","params":{"camera_device":"/dev/video0","samples":[{"pixel":[320,240],"robot_m":[0.40,0.0,0.25]},{"pixel":[420,240],"robot_m":[0.50,0.0,0.25]},{"pixel":[320,340],"robot_m":[0.40,0.10,0.25]}]}}'
```

### Step 2 — Teach a Fixed Object or Hinged Door
```bash
curl -k -X PUT https://<brain>:8080/api/v5/mesh/nodes/<node_id>/scene/frigo \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"handle_xyz":[0.36,-0.16,0.42],"hinge_xy":[0.36,-0.46],"open_angle_deg":65,"interior_xyz":[0.40,0.0,0.36],"deliver_xyz":[0.30,0.22,0.35]}'
```

## 3. Technical & Scientific Specification
- **Pose Fusion Priority** (`robot_vision_pose.estimate_target_pose`):
  1. `rgbd_direct`: direct 3D coordinates `(x, y, z)` from RGB-D / ArUco.
  2. `hand_eye_2d`: affine projection `x = o_x + s_x u`, `y = o_y + s_y v` with reprojection gate `<= 15 mm` (`node_calibration.py`).
  3. `taught_scene`: ledger-persisted anchor from section `mesh.scene`.
- **Local VLM Detection**: `detect_item_with_ollama_vlm()` queries local Ollama (`/api/generate`, JSON schema `{"found","bbox_norm","confidence"}`) using Gemma 4 Vision.
