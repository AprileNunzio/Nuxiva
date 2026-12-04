import json

import eng_service
from agenti.agent.registry import tool

KINDS_FLUID_CHECK = frozenset(['hydraulic_cylinder', 'hydraulic_line', 'hydraulic_pump'])


@tool("fluid_check",
      "Verifica con calcoli veri un circuito idraulico: cilindro (forza, velocita), tubazione (velocita, perdita di carico) o pompa (potenza e corrente); il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind hydraulic_cylinder, hydraulic_line o hydraulic_pump e i relativi dati"},
      agent="idraulica", effects=("read",))
async def fluid_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_FLUID_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
