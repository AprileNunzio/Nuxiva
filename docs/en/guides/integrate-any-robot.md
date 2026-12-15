**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/guides/integrate-any-robot.md) · [🇫🇷 Français](../../fr/guides/integrate-any-robot.md) · [🇪🇸 Español](../../es/guides/integrate-any-robot.md)

# Integrate Any Robot (Hobby to Enterprise)

## 1. In Simple Words (For Everyone)
Whether you built a \$40 cardboard arm with an Arduino, bought a Comau e.DO, or run an industrial Universal Robots UR10 in a factory, **Nuxiva speaks its language**.
You only describe your robot's bones in a standard **URDF** file and pick a driver plug — Nuxiva handles the brain, safety, voice, and motion automatically.

## 2. Practical Guide (5 Built-In Drivers)
| Driver (`driver`) | Best For | Transport | Example Config |
|---|---|---|---|
| `simulated` | Safe instant testing without hardware | In-memory digital twin | `{"driver":"simulated"}` |
| `comau_edo` | Comau e.DO 6-DOF + gripper | Ethernet ROSBridge `:9090` | `{"driver":"comau_edo","host":"192.168.12.1","port":9090}` |
| `rosbridge` | UR3/UR5/UR10, Franka, xArm, Niryo, MoveIt | ROS1/ROS2 `rosbridge_suite` | `{"driver":"rosbridge","host":"10.0.0.5","port":9090,"topic":"/joint_trajectory_controller/joint_trajectory"}` |
| `serial_gcode` | Arduino, ESP32, Dobot, hobby servo arms | USB Serial (`/dev/ttyUSB0`) | `{"driver":"serial_gcode","serial_port":"/dev/ttyUSB0","baudrate":115200}` |
| `http_rest` | Enterprise REST / PLC robot gateways | HTTP/HTTPS JSON POST | `{"driver":"http_rest","base_url":"http://10.0.0.9:8000","auth_token":"..."}` |

### Add a Custom Robot in 2 Files
1. Create `embodiment/<my_robot>/robot.urdf` with `<joint>` limits, `<origin xyz>`, and `<axis xyz>`.
2. Create `embodiment/<my_robot>/embodiment.toml` pointing to `urdf = "robot.urdf"` and safety caps (`max_velocity_rad_s`, `max_torque_nm`).

## 3. Technical & Scientific Specification
- **Factory**: `robot_driver_registry.create_robot_driver(embodiment_id, config, dry_run=False, guard=guard)` enforces `BaseRobotDriver._validate_joints()` before emitting any frame.
- **Zero-Trust Safety**: Even custom drivers cannot bypass `SafetyGuard.validate_joint_command()` or persistent E-Stop (`embodiment_safety.py`).
- **Any DOF**: `universal_ik.load_kinematic_chain()` parses 3-DOF to 7-DOF chains dynamically and auto-infers nominal link geometry for minimal URDFs.
