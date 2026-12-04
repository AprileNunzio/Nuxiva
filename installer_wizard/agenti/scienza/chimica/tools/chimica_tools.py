import json

import eng_service
from agenti.agent.registry import tool

KINDS_CHEM_CHECK = frozenset(['dilution'])


@tool("chem_check",
      "Calcola una diluizione: volume di soluzione madre e di solvente, fattore di diluizione e controllo del limite di concentrazione; non verifica compatibilità, tossicità o reazioni, e le sostanze pericolose richiedono la scheda di sicurezza e una persona qualificata",
      {"request": "JSON con kind dilution, stock_concentration, target_concentration, final_volume_ml e max_concentration facoltativo"},
      agent="chimica", effects=("read",))
async def chem_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_CHEM_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
