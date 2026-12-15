[🇬🇧 English](../../en/guides/integrate-any-robot.md) · [🇮🇹 Italiano](../../it/guides/integrate-any-robot.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/guides/integrate-any-robot.md)

# Intégrer n'importe quel robot (loisir ou entreprise)

## 1. En termes simples (pour tous)
Que vous ayez un petit bras Arduino à 40 €, un Comau e.DO ou un robot industriel UR10, **Nuxiva parle son langage**.
Décrivez simplement la géométrie du robot dans un fichier **URDF** et choisissez le pilote : Nuxiva s'occupe du cerveau, de la voix, de la sécurité et des trajectoires.

## 2. Guide pratique (5 pilotes universels intégrés)
| Pilote (`driver`) | Usage | Transport | Exemple |
|---|---|---|---|
| `simulated` | Test immédiat sans matériel | Jumeau numérique | `{"driver":"simulated"}` |
| `comau_edo` | Comau e.DO 6-DOF + pince | Ethernet ROSBridge `:9090` | `{"driver":"comau_edo","host":"192.168.12.1","port":9090}` |
| `rosbridge` | UR3/UR5/UR10, Franka, xArm, Niryo, MoveIt | ROS1/ROS2 `rosbridge_suite` | `{"driver":"rosbridge","host":"10.0.0.5","port":9090}` |
| `serial_gcode` | Arduino, ESP32, Dobot, bras servo | Série USB (`/dev/ttyUSB0`) | `{"driver":"serial_gcode","serial_port":"/dev/ttyUSB0","baudrate":115200}` |
| `http_rest` | Contrôleurs REST / passerelles PLC | HTTP/HTTPS JSON POST | `{"driver":"http_rest","base_url":"http://10.0.0.9:8000"}` |

### Ajouter un robot en 2 fichiers
1. Créez `embodiment/<mon_robot>/robot.urdf` avec `<joint>`, `<limit>`, `<origin xyz>` et `<axis xyz>`.
2. Créez `embodiment/<mon_robot>/embodiment.toml` avec `urdf = "robot.urdf"` et les plafonds de sécurité.

## 3. Spécification technique et scientifique
- **Factory** : `robot_driver_registry.create_robot_driver()` valide chaque commande via `SafetyGuard` et l'E-Stop persistant.
- **Multi-DOF** : `universal_ik.load_kinematic_chain()` supporte de 3 à 7 degrés de liberté sans dépendance lourde.
