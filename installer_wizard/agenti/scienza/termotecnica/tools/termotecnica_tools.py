import json

import eng_service
from agenti.agent.registry import tool

KINDS_HVAC_CHECK = frozenset(['heat_load'])


@tool("hvac_check",
      "Calcola il fabbisogno termico di un ambiente in regime stazionario: perdite per superficie e per ventilazione, potenza richiesta con margine e confronto con la potenza installata; i valori U devono venire dalla costruzione reale o da una fonte citata",
      {"request": "JSON con kind heat_load, delta_t_k, volume_m3, surfaces lista di {area_m2, u_w_m2k} e facoltativi air_changes_per_h, safety_margin, installed_power_w"},
      agent="termotecnica", effects=("read",))
async def hvac_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_HVAC_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
