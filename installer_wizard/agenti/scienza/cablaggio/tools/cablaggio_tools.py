import json

import eng_service
from agenti.agent.registry import tool

KINDS_WIRE_CHECK = frozenset(['wire'])


@tool("wire_check",
      "Verifica con calcoli veri un filo: portata ridotta per temperatura e fascio, caduta di tensione, perdita di potenza e sezione consigliata; il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind wire, awg, current_a, length_m (solo andata), voltage_v, insulation_c, bundle, ambient_c, max_drop_pct"},
      agent="cablaggio", effects=("read",))
async def wire_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_WIRE_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
