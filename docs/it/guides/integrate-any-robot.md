[🇬🇧 English](../../en/guides/integrate-any-robot.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/guides/integrate-any-robot.md) · [🇪🇸 Español](../../es/guides/integrate-any-robot.md)

# Integrare qualsiasi robot (economico o enterprise)

## 1. Spiegato semplice (per tutti)
Che tu abbia costruito un braccetto da 40€ con Arduino, comprato un Comau e.DO o gestisca un robot industriale Universal Robots UR10 in fabbrica, **Nuxiva parla la sua lingua**.
Ti basta descrivere le "ossa" del robot in un file **URDF** standard e scegliere il driver: Nuxiva gestisce da solo cervello, voce, sicurezza e movimenti.

## 2. Guida pratica (5 driver universali integrati)
| Driver (`driver`) | Ideale per | Trasporto | Configurazione esempio |
|---|---|---|---|
| `simulated` | Test immediato in sicurezza senza hardware | Gemello digitale in memoria | `{"driver":"simulated"}` |
| `comau_edo` | Comau e.DO 6-DOF + gripper | Ethernet ROSBridge `:9090` | `{"driver":"comau_edo","host":"192.168.12.1","port":9090}` |
| `rosbridge` | UR3/UR5/UR10, Franka, xArm, Niryo, MoveIt | ROS1/ROS2 `rosbridge_suite` | `{"driver":"rosbridge","host":"10.0.0.5","port":9090,"topic":"/joint_trajectory_controller/joint_trajectory"}` |
| `serial_gcode` | Arduino, ESP32, Dobot, bracci servo hobby | Seriale USB (`/dev/ttyUSB0`) | `{"driver":"serial_gcode","serial_port":"/dev/ttyUSB0","baudrate":115200}` |
| `http_rest` | Controller enterprise REST / gateway PLC | HTTP/HTTPS JSON POST | `{"driver":"http_rest","base_url":"http://10.0.0.9:8000","auth_token":"..."}` |

### Aggiungere un nuovo robot in 2 file
1. Crea `embodiment/<mio_robot>/robot.urdf` con `<joint>`, `<limit>`, `<origin xyz>` e `<axis xyz>`.
2. Crea `embodiment/<mio_robot>/embodiment.toml` indicando `urdf = "robot.urdf"` e i tetti di sicurezza (`max_velocity_rad_s`, `max_torque_nm`).

## 3. Specifica tecnica e scientifica
- **Factory**: `robot_driver_registry.create_robot_driver(embodiment_id, config, dry_run=False, guard=guard)` impone `BaseRobotDriver._validate_joints()` prima di ogni trasmissione.
- **Sicurezza Zero-Trust**: nessun driver può aggirare `SafetyGuard.validate_joint_command()` né l'E-Stop persistente (`embodiment_safety.py`).
- **Qualsiasi DOF**: `universal_ik.load_kinematic_chain()` legge catene da 3 a 7 assi e inferisce automaticamente la geometria di fallback per URDF minimali.
