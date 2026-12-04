import json

import eng_service
from agenti.agent.registry import tool

KINDS_PACK_CHECK = frozenset(['pallet_load'])


@tool("pack_check",
      "Calcola il carico di un bancale: scatole per strato nella migliore orientazione, strati, scatole per spazio e per peso, peso totale e riempimento; non verifica resistenza all'impilamento né regole del corriere",
      {"request": "JSON con kind pallet_load, box_length_cm, box_width_cm, box_height_cm, box_kg, pallet_length_cm, pallet_width_cm, max_height_cm, max_load_kg e overhang_cm facoltativo"},
      agent="logistica", effects=("read",))
async def pack_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_PACK_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
