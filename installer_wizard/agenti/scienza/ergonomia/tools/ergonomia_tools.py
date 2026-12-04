import json

import eng_service
from agenti.agent.registry import tool

KINDS = frozenset(['body_load'])


@tool("body_check",
      "Verifica con calcoli veri il carico di un dispositivo indossato: rapporto con la massa del corpo e con i singoli segmenti (testa, tronco, braccio, avambraccio, mano, coscia, gamba, piede); il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind body_load, body_mass_kg, suit_mass_kg, worn [{segment, mass_kg}], max_total_ratio, max_segment_ratio"},
      agent="ergonomia", effects=("read",))
async def body_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
