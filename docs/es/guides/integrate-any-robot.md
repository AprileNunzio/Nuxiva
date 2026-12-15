[🇬🇧 English](../../en/guides/integrate-any-robot.md) · [🇮🇹 Italiano](../../it/guides/integrate-any-robot.md) · [🇫🇷 Français](../../fr/guides/integrate-any-robot.md) · **[🇪🇸 Español]**

# Integrar cualquier robot (económico o empresarial)

## 1. En palabras simples (para todos)
Tanto si construiste un brazo con Arduino de 40 €, usas un Comau e.DO o operas un UR10 industrial, **Nuxiva habla su idioma**.
Solo describes el esqueleto del robot en un archivo **URDF** estándar y eliges el driver: Nuxiva gestiona cerebro, voz, seguridad y trayectorias.

## 2. Guía práctica (5 controladores universales integrados)
| Driver (`driver`) | Uso ideal | Transporte | Ejemplo |
|---|---|---|---|
| `simulated` | Pruebas seguras sin hardware | Gemelo digital en memoria | `{"driver":"simulated"}` |
| `comau_edo` | Comau e.DO 6-DOF + pinza | Ethernet ROSBridge `:9090` | `{"driver":"comau_edo","host":"192.168.12.1","port":9090}` |
| `rosbridge` | UR3/UR5/UR10, Franka, xArm, Niryo, MoveIt | ROS1/ROS2 `rosbridge_suite` | `{"driver":"rosbridge","host":"10.0.0.5","port":9090}` |
| `serial_gcode` | Arduino, ESP32, Dobot, brazos servo | Serie USB (`/dev/ttyUSB0`) | `{"driver":"serial_gcode","serial_port":"/dev/ttyUSB0","baudrate":115200}` |
| `http_rest` | Controladores REST / pasarelas PLC | HTTP/HTTPS JSON POST | `{"driver":"http_rest","base_url":"http://10.0.0.9:8000"}` |

### Añadir un robot en 2 archivos
1. Crea `embodiment/<mi_robot>/robot.urdf` con `<joint>`, `<limit>`, `<origin xyz>` y `<axis xyz>`.
2. Crea `embodiment/<mi_robot>/embodiment.toml` con `urdf = "robot.urdf"` y límites de seguridad.

## 3. Especificación técnica y científica
- **Factory**: `robot_driver_registry.create_robot_driver()` valida cada articulación con `SafetyGuard` y el E-Stop persistente.
- **Cualquier DOF**: `universal_ik.load_kinematic_chain()` soporta cadenas de 3 a 7 ejes dinámicamente.
