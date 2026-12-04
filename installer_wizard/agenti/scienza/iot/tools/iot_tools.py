import json

import eng_service
from agenti.agent.registry import tool

KINDS_LINK_CHECK = frozenset(['link_budget'])


@tool("link_check",
      "Calcola il bilancio di un collegamento radio: perdita nello spazio libero, potenza ricevuta e margine rispetto alla sensibilità del ricevitore; la sensibilità va presa dalla scheda tecnica e la trasmissione radio segue le regole locali di banda, potenza e ciclo di lavoro",
      {"request": "JSON con kind link_budget, tx_dbm, freq_mhz, distance_km, rx_sensitivity_dbm e tx_gain_dbi, rx_gain_dbi, extra_loss_db, margin_required_db facoltativi"},
      agent="iot", effects=("read",))
async def link_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_LINK_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
