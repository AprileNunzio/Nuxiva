import json

from agenti.meccanica import service
from agenti.agent.registry import tool


@tool("mech_check",
      "verifica con calcoli veri una trave (tensione, freccia, margine di sicurezza) o un gruppo di bulloni, senza alcun effetto; "
      "il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind beam o bolt_group; trave: material, support, length_mm, section, load; bulloni: size, class, count, shear_n, tension_n"},
      agent="meccanica", effects=("read",))
async def mech_check(request: str) -> str:
    try:
        return json.dumps(service.check(request), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
