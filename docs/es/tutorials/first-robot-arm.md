[🇬🇧 English](../../en/tutorials/first-robot-arm.md) · [🇮🇹 Italiano](../../it/tutorials/first-robot-arm.md) · [🇫🇷 Français](../../fr/tutorials/first-robot-arm.md) · **[🇪🇸 Español]**

# Tu primer brazo robótico («Ferro Vecchio»)

## 1. En palabras simples (para todos)
Imagina un brazo robótico en tu cocina llamado **«Ferro Vecchio»** junto a la nevera, con una webcam USB como ojos.
Desde el salón dices: *«Dile a Ferro Vecchio que me traiga una bebida de la nevera.»*
1. El **Cerebro** (tu servidor i7 con Gemma 4) entiende tu voz y sabe que Ferro Vecchio está en la cocina.
2. La **Raspberry Pi** comprueba que no hay obstáculos, abre la puerta siguiendo su arco de bisagra, mira dentro con la webcam, coge la bebida, te la entrega y cierra la puerta.
3. Si no hay bebida, cierra la nevera y te avisa por voz.

## 2. Guía práctica (paso a paso)
```mermaid
flowchart LR
  Voice["Voz desde cualquier habitación"] --> Brain["Servidor i7 (GPU 16 GB + Ollama Gemma 4)"]
  Brain -->|Tarea Mesh firmada| RPi["Raspberry Pi (Wi-Fi + Webcam USB)"]
  RPi -->|Ethernet ROSBridge :9090| Edo["Comau e.DO ('Ferro Vecchio')"]
```

### Paso 1 — Configura el nombre vocal (sin cambiar el ID del sistema)
En **Panel de Control → Red → nodo Raspberry → Rol, Hardware y Pinout**:
- **Nombre vocal (`display_name`)**: `Ferro Vecchio` (Alias: `el brazo`, `edo`)
- **Embodiment**: `comau_edo` · **Driver**: `comau_edo` · **Host**: `192.168.12.1` · **Puerto**: `9090`

### Paso 2 — Ejecuta la autocalibración (`hand_eye` + `joints_homing`)
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/calibrate \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"mode":"hand_eye"}'
```

### Paso 3 — Enseña una sola vez el tirador y el arco de la nevera
```bash
curl -k -X PUT https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/scene/frigo \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"handle_xyz":[0.36,-0.16,0.42],"hinge_xy":[0.36,-0.46],"open_angle_deg":65,"interior_xyz":[0.40,0.0,0.36],"deliver_xyz":[0.30,0.22,0.35]}'
```

### Paso 4 — Prueba en simulador (`dry_run: true`) y luego en real (`dry_run: false`)
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/execute \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"action":"fetch_item","item":"cerveza","source":"frigo","dry_run":true,"speed_pct":25}'
```

## 3. Especificación técnica y científica
- **Resolución vocal**: `MeshStateLedger.resolve_node("Ferro Vecchio", required_scope="actuators.bounded")`.
- **Cinemática**: `universal_ik.solve_ik` sobre `embodiment/comau_edo/edo.urdf` (Levenberg-Marquardt 3×3 multi-start, `tol_m=0.002`).
- **Seguridad**: validación por `SafetyGuard` (límites URDF + E-Stop persistente) y reflejos vitales `node_vitals`.
