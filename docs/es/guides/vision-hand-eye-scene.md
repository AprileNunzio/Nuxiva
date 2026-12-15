[🇬🇧 English](../../en/guides/vision-hand-eye-scene.md) · [🇮🇹 Italiano](../../it/guides/vision-hand-eye-scene.md) · [🇫🇷 Français](../../fr/guides/vision-hand-eye-scene.md) · **[🇪🇸 Español]**

# Visión 3D, Calibración Hand-Eye y Enseñanza de Escena

## 1. En palabras simples (para todos)
Una webcam solo ve una imagen plana en 2D. La **calibración Hand-Eye** enseña al robot a traducir píxeles en centímetros reales.
Después **Gemma 4 Vision** localiza el objeto y la **enseñanza de escena** recuerda el tirador de la nevera.

## 2. Guía práctica
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/<node_id>/calibrate \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"mode":"hand_eye"}'
```
Luego guarda la escena en `PUT /api/v5/mesh/nodes/<node_id>/scene/frigo`.

## 3. Especificación técnica y científica
- **Fusión de pose** (`robot_vision_pose.estimate_target_pose`): `rgbd_direct` → `hand_eye_2d` (error ≤ 15 mm) → `taught_scene` (ledger `mesh.scene`).
- **Detección VLM**: `detect_item_with_ollama_vlm()` consulta Ollama local (Gemma 4 Vision) con respuesta JSON estructurada.
