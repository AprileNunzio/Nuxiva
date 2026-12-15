**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/reference/urdf-and-embodiment.md) · [🇫🇷 Français](../../fr/reference/urdf-and-embodiment.md) · [🇪🇸 Español](../../es/reference/urdf-and-embodiment.md)

# URDF, `embodiment.toml` & HAL Drivers Reference

## 1. In Simple Words (For Everyone)
An **Embodiment** is a robot's passport: it tells Nuxiva what kind of body it has (a PC, a Raspberry Pi, an ESP32, or a 6-axis robot arm) and how far its joints can safely bend.

## 2. Built-In Embodiments (`embodiment/`)
`comau_edo` · `robot_template` · `pc_brain` · `pc_linux` · `raspberry_edge` · `esp32_voice` · `smart_hub` · `smartphone` · `tv_android` · `satellite`.

### Minimal URDF Joint Example
```xml
<joint name="j1" type="revolute">
  <parent link="base_link"/><child link="link_1"/>
  <origin xyz="0 0 0.337" rpy="0 0 0"/>
  <axis xyz="0 0 1"/>
  <limit lower="-3.14" upper="3.14" effort="30.0" velocity="1.5"/>
</joint>
```

## 3. Technical & Scientific Specification
- JSON Schema: `contracts/schemas/embodiment.schema.json`.
- Safety parser: `embodiment_safety.parse_urdf_limits()` + `universal_ik.load_kinematic_chain()`.
- HAL drivers (`robot_driver_registry.py`): `simulated`, `comau_edo`, `rosbridge`, `serial_gcode`, `http_rest`.
