[🇬🇧 English](../../en/tutorials/first-robot-arm.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/tutorials/first-robot-arm.md) · [🇪🇸 Español](../../es/tutorials/first-robot-arm.md)

# Il tuo primo braccio robotico ("Ferro Vecchio")

## 1. Spiegato semplice (per tutti)
Immagina di avere in cucina un braccio robotico amico chiamato **"Ferro Vecchio"** accanto al frigo, con una piccola webcam USB che fa da occhi.
Dal salotto dici semplicemente: *"Dì a Ferro Vecchio di prendermi una birra dal frigo."*
1. Il **Cervello** (il tuo server i7 con Gemma 4) capisce la tua voce e sa che Ferro Vecchio è in cucina accanto al frigo.
2. La **Raspberry Pi** collegata al braccio controlla che non ci siano ostacoli, apre lo sportello seguendo la sua curva naturale, guarda dentro con la webcam, prende la birra, te la porge e richiude il frigo!
3. Se la birra non c'è, richiude lo sportello e te lo dice a voce.

## 2. Guida pratica (setup completo end-to-end)
```mermaid
flowchart LR
  Voice["Voce da qualsiasi stanza"] --> Brain["Server i7 (16GB GPU + Ollama Gemma 4)"]
  Brain -->|Task Mesh firmato| RPi["Raspberry Pi (Wi-Fi + Webcam USB)"]
  RPi -->|Ethernet ROSBridge :9090| Edo["Comau e.DO ('Ferro Vecchio')"]
```

### Passo 1 — Dai il nome al nodo (non serve rinominare l'ID tecnico!)
In **Pannello di Controllo → Rete → nodo Raspberry → Ruolo, Hardware & Pinout**:
- **Nome vocale (`display_name`)**: `Ferro Vecchio` (Alias: `il braccio`, `edo`)
- **Embodiment**: `comau_edo` · **Driver**: `comau_edo` · **Host**: `192.168.12.1` · **Porta**: `9090`
- **Stanza**: `cucina` · **Oggetti vicini**: `frigo`

### Passo 2 — Esegui l'autocalibrazione (`hand_eye` + `joints_homing`)
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/calibrate \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"mode":"hand_eye"}'
```

### Passo 3 — Insegna una sola volta maniglia e arco del frigo
```bash
curl -k -X PUT https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/scene/frigo \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"handle_xyz":[0.36,-0.16,0.42],"hinge_xy":[0.36,-0.46],"open_angle_deg":65,"interior_xyz":[0.40,0.0,0.36],"deliver_xyz":[0.30,0.22,0.35]}'
```

### Passo 4 — Testa in simulazione sicura (`dry_run: true`), poi passa al reale (`dry_run: false`)
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/execute \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"action":"fetch_item","item":"birra","source":"frigo","dry_run":true,"speed_pct":25}'
```

## 3. Specifica tecnica e scientifica
- **Risoluzione vocale**: `MeshStateLedger.resolve_node("Ferro Vecchio", required_scope="actuators.bounded")` riconosce ID, `display_name` e `aliases`.
- **Cinematica**: `universal_ik.solve_ik` risolve la cinematica inversa 6-DOF su `embodiment/comau_edo/edo.urdf` con Levenberg-Marquardt 3×3 multi-start (`tol_m=0.002`).
- **Interblocchi di sicurezza**: ogni giunto passa da `SafetyGuard` (limiti URDF posizione/velocità/coppia + E-Stop persistente) e dai riflessi `node_vitals` (`block_heavy_tasks` con batteria ≤ 15% o temp ≥ 80 °C).
