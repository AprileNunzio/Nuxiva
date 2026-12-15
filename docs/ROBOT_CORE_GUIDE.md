# Nuxiva Robot Core Engineering Guide

This guide explains how to use **Nuxiva** as a universal core to build and operate **any physical robot** — a 6-DoF arm, wheeled rover, quadruped, or full humanoid with head, arms, grippers, legs, and tactile sensors — without rewriting cognition or safety layers.

---

## 1. Core Architecture (Perceive → Think → Reflexes → Act)

Nuxiva strictly separates **cognition**, **body**, and **external environment**:

```text
senses/         Perception (hearing, vision, touch, proprioception/IMU, interoception)
mind/           Cognition (memory, reasoning, planning, 3D spatial world model)
reflexes/       Spinal cord (inviolable physical limits, collisions, <1ms E-Stop)
action/         Effectors (voice, gaze, arm/hand manipulation, leg/wheel locomotion)

devices/        Raw hardware drivers (CAN, Serial/RS-485, GPIO, USB, Network, ROS 2, Matter)
embodiment/     The robot's BODY (URDF geometry, joints, torque & velocity limits)
habitat/        External ENVIRONMENT (home cameras, lights, locks in the same 3D map)
immune/         Immune system (sandbox, Ed25519 signatures, policy, consent)
```

**Golden rule:** perception algorithms (`senses/`) and cognition (`mind/`) never talk directly to motors. Every physical command passes through `action/` and is validated by `SafetyGuard` (`reflexes/`) before reaching hardware drivers in `devices/`.

---

## 2. Defining a New Robot (`embodiment/` + URDF)

To run Nuxiva on a new robot (e.g. `my_humanoid`), create `embodiment/my_humanoid/` based on `embodiment/robot_template/`:

```text
embodiment/my_humanoid/
├── embodiment.toml     # Identity, hardware transports, global safety caps, senses/actions
└── robot.urdf          # Standard URDF kinematics: torso, head, arms, grippers, legs
```

### 2.1 `embodiment.toml`

```toml
[embodiment]
id = "my_humanoid"
name = "My Humanoid Mk1"
kind = "humanoid"        # workstation | arm | rover | humanoid | drone | custom
urdf = "robot.urdf"

[drivers]
transports = ["can", "serial", "gpio", "usb", "network", "ros2"]

[safety]
estop_required = true
max_velocity_rad_s = 2.0
max_torque_nm = 80.0
clamp_instead_of_reject = false   # false = reject out-of-bounds commands (recommended)

[senses]
hearing = ["capture", "denoise", "separation", "vad", "wakeword", "stt", "language_id"]
vision = ["detection", "face", "gesture", "gait", "depth", "slam"]
touch = ["tactile"]
proprioception = ["imu"]
interoception = ["vitals"]

[actions]
voice = ["tts"]
gaze = ["ptz"]
manipulation = ["control"]
locomotion = ["navigation"]
environment = ["domotics"]
```

Activate your robot body via environment variable:

```bash
export NUXIVA_EMBODIMENT=my_humanoid
```

### 2.2 Full Humanoid URDF (Head, Arms, Grippers, Legs)

`embodiment/robot_template/robot.urdf` ships with a ready-to-customize humanoid skeleton:
- **Torso & Head**: `waist_yaw`, `head_pan`, `head_tilt`
- **Left & Right Arms**: `left_arm_shoulder`, `left_arm_elbow`, `left_gripper` (and `right_*`)
- **Left & Right Legs**: `left_leg_hip`, `left_leg_knee`, `left_leg_ankle` (and `right_*`)

Each `<joint>` declares real mechanical limits:

```xml
<joint name="left_leg_knee" type="revolute">
  <parent link="left_thigh_link"/>
  <child link="left_shin_link"/>
  <limit lower="0.0" upper="2.10" effort="80.0" velocity="1.5"/>
</joint>
```

`embodiment_safety.py` parses the URDF at runtime and enforces **the stricter bound** between per-joint URDF limits and global `[safety]` caps.

---

## 3. Connecting Real Hardware (Motors, Sensors, Buses)

Place transport drivers in `devices/drivers/` and hardware abstractions in `devices/classes/`:

| Subsystem | Recommended Transport | Directory | Notes |
|---|---|---|---|
| High-torque leg/arm actuators (BLDC, ODrive, MIT-style) | **SocketCAN / CAN-FD** | `devices/drivers/can/` | 200–1000 Hz closed loop, torque & thermal telemetry |
| Smart servos (Dynamixel, Feetech, hands/head) | **RS-485 / Serial** | `devices/drivers/serial/` | 1–4 Mbps daisy-chain, position & current feedback |
| Tactile arrays, limit switches, hardware E-Stop | **GPIO / I2C / SPI** | `devices/drivers/gpio/` | Physical E-Stop must cut actuator power independently of software |
| RGB-D cameras (RealSense, OAK-D) & mic arrays | **USB 3 / MIPI** | `devices/drivers/usb/` | Streams published to `senses/vision/*` and `senses/hearing/*` |
| Home IP cameras, Ethernet LiDAR, ROS 2 bridge | **Network / ONVIF / ROS 2** | `devices/drivers/network/` | External home devices bind in `habitat/`, not `embodiment/` |

---

## 4. Inviolable Hardware Safety (`SafetyGuard` + E-Stop)

No LLM, skill, or third-party Store algorithm can bypass physical safety limits:

1. **Joint command validation**:
   ```python
   from embodiment_safety import safety_guard
   cmd = safety_guard.validate_joint_command(
       "left_arm_shoulder",
       position_rad=0.6,
       velocity_rad_s=1.0,
       torque_nm=12.0,
   )
   ```
   Any out-of-range position, velocity, or torque raises `SafetyViolation` and blocks actuation.
2. **Persistent E-Stop (Port 8080 API)**:
   - Engage immediately: `POST /api/anatomy/estop` with `{"engaged": true, "reason": "obstacle"}`
   - Inspect body & joints: `GET /api/anatomy/embodiment`
   - Reset manually: `POST /api/anatomy/estop` with `{"engaged": false}`
   - State is persisted to `STATE_DIR/estop.json` so E-Stop survives onboard computer reboots.
3. **Mandatory hardware STO**: Always pair software E-Stop with a physical Normally-Closed (NC) Safe Torque Off cutoff on arm and leg motor power rails.

---

## 5. Building, Signing & Installing Robot Algorithms (`.nxpkg`)

Any robot capability is a pluggable slot where developers can publish signed alternatives:

- `senses.vision.gesture` — hand gesture recognition
- `senses.vision.depth` / `senses.vision.slam` — depth estimation & 3D SLAM
- `senses.touch.tactile` — grip force & contact sensing
- `senses.proprioception.imu` — balance, orientation & IMU fusion
- `action.manipulation.control` — inverse kinematics (IK) & grasping
- `action.locomotion.navigation` — bipedal/quadruped gait or wheeled navigation

### End-to-End SDK Workflow (`scripts/nuxiva_algo.py`)

```bash
# 1. Generate an Ed25519 author signing keypair (once)
python3 scripts/nuxiva_algo.py keygen --out ./my_keys

# 2. Scaffold a new algorithm for any robot slot
python3 scripts/nuxiva_algo.py init action.locomotion.navigation bipedal_gait_v1 --author "Nunzio" --out ./dev

# 3. Implement run(payload) in ./dev/bipedal_gait_v1/payload/algo.py and test conformance
python3 scripts/nuxiva_algo.py test ./dev/bipedal_gait_v1

# 4. Pack and sign as a portable .nxpkg archive
python3 scripts/nuxiva_algo.py pack ./dev/bipedal_gait_v1 \
  --key ./my_keys/author_private.pem \
  --out ./bipedal_gait_v1.nxpkg

# 5. Verify Ed25519 signature, permissions, and SHA-256 checksums
python3 scripts/nuxiva_algo.py verify ./bipedal_gait_v1.nxpkg --require-signature

# 6. Install onto any robot (or upload the .nxpkg directly on port 8080)
python3 scripts/nuxiva_algo.py install ./bipedal_gait_v1.nxpkg --require-signature
```

### Runtime Protections
- **Least privilege**: perception slots (`senses.*`) can never request `actuators = true` or host filesystem access.
- **AST audit + timeout**: unsafe code (`subprocess`, `eval`, undeclared network) is blocked before execution.
- **Automatic fallback**: if a third-party algorithm crashes or exceeds its latency budget, `AnatomyDispatcher` transparently falls back to Nuxiva's built-in default so the robot stays stable.

---

## 6. Connecting the Robot to a Home (`habitat/`)

A robot operating inside a home fuses its own body sensors (`embodiment`) with external room sensors (`habitat`). Declare external devices in `habitat/homes/<home>/bindings.toml`:

```toml
[[device]]
id = "cam_living_room"
class = "cameras"
driver = "network/onvif"
room = "living_room"
owner = "home"
pose = [2.5, 0.0, 2.4]
```

`mind/world_model/spatial` unifies robot pose and room cameras in a single 3D coordinate frame while keeping body and home security/consent policies strictly separate.

---

## 7. Hardware Auto-Fit & Port 8080 Control

On any onboard computer (Raspberry Pi, NVIDIA Jetson Orin, x86_64 SBC):
1. Open **http://<robot-ip>:8080** → **Algorithms** → **Module Selector**.
2. Click **Hardware Auto-Fit**: Nuxiva probes CPU arch, RAM, and GPU and selects the optimal profile (`low_power` for <= 4 GB RAM edge boards, `default` for standard hosts, `max_quality` for GPU workstations/Jetson).
3. Click **Install .nxpkg** to load signed algorithms from Nuxiva Store or local builds.
4. Click **Test** on any engine to run live conformance vectors and inspect latency before activating it on physical hardware.
