import json

import eng_service
from agenti.agent.registry import tool

KINDS = frozenset(['joint_drive'])


@tool("joint_check",
      "Verifica con calcoli veri un giunto motorizzato: coppia statica e dinamica, coppia e corrente del motore dopo il riduttore, giri, potenza; il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind joint_drive, mass_kg, lever_m, angle_deg, accel_rad_s2, gear_ratio, kt_nm_per_a, rated_current_a, joint_speed_deg_s, no_load_rpm"},
      agent="robotica", effects=("read",))
async def joint_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
