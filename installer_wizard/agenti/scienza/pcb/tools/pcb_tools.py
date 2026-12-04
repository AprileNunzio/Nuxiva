import json

import eng_service
from agenti.agent.registry import tool

KINDS_PCB_CHECK = frozenset(['trace_width', 'microstrip'])


@tool("pcb_check",
      "Verifica con calcoli veri un circuito stampato: larghezza minima di una pista per corrente e salto termico (curve IPC-2221) oppure impedenza di una linea microstrip; per alta velocità servono la pila di strati del fabbricante e un risolutore di campo",
      {"request": "JSON con kind trace_width (current_a, temp_rise_c, copper_oz, layer, available_width_mm) oppure microstrip (line microstrip, width_mm, height_mm, thickness_mm, er, target_ohm)"},
      agent="pcb", effects=("read",))
async def pcb_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_PCB_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
