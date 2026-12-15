[🇬🇧 English](../../en/tutorials/first-robot-arm.md) · [🇮🇹 Italiano](../../it/tutorials/first-robot-arm.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/tutorials/first-robot-arm.md)

# Votre premier bras robotique (« Ferro Vecchio »)

## 1. En termes simples (pour tous)
Imaginez un bras robotique dans votre cuisine nommé **« Ferro Vecchio »** à côté du frigo, avec une webcam USB qui lui sert d'yeux.
Depuis le salon, vous dites : *« Dis à Ferro Vecchio de m'apporter une boisson du frigo. »*
1. Le **Cerveau** (votre PC i7 avec Gemma 4) comprend votre demande et sait que Ferro Vecchio est dans la cuisine.
2. Le **Raspberry Pi** vérifie que la zone est libre, ouvre la porte en suivant son arc de charnière, vérifie l'intérieur avec la webcam, saisit la boisson, vous la tend et referme la porte !
3. Si la boisson est absente, il referme le frigo et vous prévient à haute voix.

## 2. Guide pratique (configuration complète)
```mermaid
flowchart LR
  Voice["Voix depuis toute pièce"] --> Brain["Serveur i7 (GPU 16 Go + Ollama Gemma 4)"]
  Brain -->|Tâche Mesh signée| RPi["Raspberry Pi (Wi-Fi + Webcam USB)"]
  RPi -->|Ethernet ROSBridge :9090| Edo["Comau e.DO ('Ferro Vecchio')"]
```

### Étape 1 — Nommer le nœud (inutile de changer le hostname système)
Dans **Panneau de contrôle → Réseau → nœud Raspberry → Rôle, Matériel & Brochage** :
- **Nom vocal (`display_name`)** : `Ferro Vecchio` (Alias : `le bras`, `edo`)
- **Embodiment** : `comau_edo` · **Pilote** : `comau_edo` · **Hôte** : `192.168.12.1` · **Port** : `9090`

### Étape 2 — Lancer l'autocalibration (`hand_eye` + `joints_homing`)
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/calibrate \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"mode":"hand_eye"}'
```

### Étape 3 — Enseigner une fois la poignée et l'arc du frigo
```bash
curl -k -X PUT https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/scene/frigo \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"handle_xyz":[0.36,-0.16,0.42],"hinge_xy":[0.36,-0.46],"open_angle_deg":65,"interior_xyz":[0.40,0.0,0.36],"deliver_xyz":[0.30,0.22,0.35]}'
```

### Étape 4 — Tester en jumeau simulé (`dry_run: true`), puis en réel (`dry_run: false`)
```bash
curl -k -X POST https://<brain>:8080/api/v5/mesh/nodes/rpi-cucina/execute \
  -H "Authorization: Bearer <TOKEN>" -H "Content-Type: application/json" \
  -d '{"action":"fetch_item","item":"biere","source":"frigo","dry_run":true,"speed_pct":25}'
```

## 3. Spécification technique et scientifique
- **Résolution vocale** : `MeshStateLedger.resolve_node("Ferro Vecchio", required_scope="actuators.bounded")`.
- **Cinématique** : `universal_ik.solve_ik` sur `embodiment/comau_edo/edo.urdf` (Levenberg-Marquardt 3×3 multi-start, `tol_m=0.002`).
- **Sécurité** : validation par `SafetyGuard` (limites URDF + E-Stop persistant) et réflexes vitaux `node_vitals`.
