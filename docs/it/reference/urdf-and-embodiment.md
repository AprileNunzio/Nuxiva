[🇬🇧 English](../../en/reference/urdf-and-embodiment.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/reference/urdf-and-embodiment.md) · [🇪🇸 Español](../../es/reference/urdf-and-embodiment.md)

# Reference URDF, `embodiment.toml` e Driver HAL

## 1. Spiegato semplice (per tutti)
L'**Embodiment** è il passaporto fisico di un dispositivo o robot: dice a Nuxiva che corpo ha (PC, Raspberry, ESP32 o braccio robotico) e fin dove può muoversi in sicurezza.

## 2. Embodiment integrati (`embodiment/`)
`comau_edo` · `robot_template` · `pc_brain` · `pc_linux` · `raspberry_edge` · `esp32_voice` · `smart_hub` · `smartphone` · `tv_android` · `satellite`.

### Esempio giunto URDF
```xml
<joint name="j1" type="revolute">
  <parent link="base_link"/><child link="link_1"/>
  <origin xyz="0 0 0.337" rpy="0 0 0"/>
  <axis xyz="0 0 1"/>
  <limit lower="-3.14" upper="3.14" effort="30.0" velocity="1.5"/>
</joint>
```

## 3. Specifica tecnica e scientifica
- Schema JSON: `contracts/schemas/embodiment.schema.json`.
- Parser sicurezza & cinematica: `embodiment_safety.parse_urdf_limits()` e `universal_ik.load_kinematic_chain()`.
- Driver HAL (`robot_driver_registry.py`): `simulated`, `comau_edo`, `rosbridge`, `serial_gcode`, `http_rest`.
