[🇬🇧 English](../../en/guides/vision-hand-eye-scene.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/guides/vision-hand-eye-scene.md) · [🇪🇸 Español](../../es/guides/vision-hand-eye-scene.md)

# Visione 3D, Calibrazione Hand-Eye e Insegnamento Scena

## 1. Spiegato semplice (per tutti)
Quando guardi una tazza sul tavolo, il tuo cervello sa esattamente quanto allungare il braccio. Una webcam USB invece vede solo un'immagine piatta 2D!
La **Calibrazione Hand-Eye** insegna al robot a tradurre i pixel della webcam in centimetri reali.
Poi **Gemma 4 Vision** riconosce l'oggetto (*"la bottiglia è lì!"*) e l'**Insegnamento Scena** ricorda i punti fissi come la maniglia del frigo.

## 2. Guida pratica
### Passo 1 — Calibra Webcam ↔ Robot (`hand_eye`)
Invia almeno 3 punti di corrispondenza (`pixel [u, v]` ↔ `robot_m [x, y, z]`):
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/<node_id>/calibrate \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"mode":"hand_eye","params":{"camera_device":"/dev/video0","samples":[{"pixel":[320,240],"robot_m":[0.40,0.0,0.25]},{"pixel":[420,240],"robot_m":[0.50,0.0,0.25]},{"pixel":[320,340],"robot_m":[0.40,0.10,0.25]}]}}'
```

### Passo 2 — Insegna un oggetto fisso o uno sportello
```bash
curl -k -X PUT https://<brain>:8080/api/v5/mesh/nodes/<node_id>/scene/frigo \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"handle_xyz":[0.36,-0.16,0.42],"hinge_xy":[0.36,-0.46],"open_angle_deg":65,"interior_xyz":[0.40,0.0,0.36],"deliver_xyz":[0.30,0.22,0.35]}'
```

## 3. Specifica tecnica e scientifica
- **Priorità di fusione posa** (`robot_vision_pose.estimate_target_pose`):
  1. `rgbd_direct`: coordinate 3D dirette `(x, y, z)` da camera RGB-D / ArUco.
  2. `hand_eye_2d`: proiezione affine `x = o_x + s_x u`, `y = o_y + s_y v` con soglia di riproiezione `<= 15 mm` (`node_calibration.py`).
  3. `taught_scene`: ancore persistenti nella sezione `mesh.scene` del ledger.
- **VLM locale**: `detect_item_with_ollama_vlm()` interroga Ollama locale (`/api/generate`, JSON `{"found","bbox_norm","confidence"}`) con Gemma 4 Vision.
