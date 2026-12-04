import json

import eng_service
from agenti.agent.registry import tool

KINDS_WELD_CHECK = frozenset(['weld_fillet'])


@tool("weld_check",
      "Verifica con calcoli veri una saldatura d'angolo (gola, tensione di taglio, capacità, lunghezza minima); la resistenza del metallo d'apporto va citata da una fonte e il lavoro richiede sempre un saldatore qualificato; il risultato dice cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind weld_fillet, leg_mm, length_mm, force_n, filler_uts_mpa, safety_factor_required"},
      agent="saldature", effects=("read",))
async def weld_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_WELD_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
