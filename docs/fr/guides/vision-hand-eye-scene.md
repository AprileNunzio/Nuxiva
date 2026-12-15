[🇬🇧 English](../../en/guides/vision-hand-eye-scene.md) · [🇮🇹 Italiano](../../it/guides/vision-hand-eye-scene.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/guides/vision-hand-eye-scene.md)

# Vision 3D, Calibration Hand-Eye et Apprentissage de Scène

## 1. En termes simples (pour tous)
Une webcam ne voit qu'une image plate en 2D. La **calibration Hand-Eye** apprend au robot comment convertir chaque pixel en centimètres réels.
**Gemma 4 Vision** repère ensuite l'objet et l'**apprentissage de scène** mémorise la poignée du frigo.

## 2. Guide pratique
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/<node_id>/calibrate \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"mode":"hand_eye"}'
```
Puis enregistrez la scène via `PUT /api/v5/mesh/nodes/<node_id>/scene/frigo`.

## 3. Spécification technique et scientifique
- **Fusion de pose** (`robot_vision_pose.estimate_target_pose`) : `rgbd_direct` → `hand_eye_2d` (erreur ≤ 15 mm) → `taught_scene` (ledger `mesh.scene`).
- **Détection VLM** : `detect_item_with_ollama_vlm()` interroge Ollama local (Gemma 4 Vision) en sortie JSON structurée.
