import json

import eng_service
from agenti.agent.registry import tool

KINDS_STRUCTURE_CHECK = frozenset(['beam', 'bolt_joint'])


@tool("structure_check",
      "Verifica con calcoli veri una trave (tensione, freccia, coefficiente di sicurezza, massa) o un giunto bullonato (tensione equivalente e coefficiente): le proprietà del materiale vanno date dall'esperto e devono venire da una fonte citata; il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind beam (section rect|round|tube, support cantilever|simply_supported, load point|uniform, length_m, force_n, yield_mpa, modulus_gpa) oppure bolt_joint (diameter_mm, pitch_mm, bolts, tension_n, shear_n, yield_mpa)"},
      agent="materiali", effects=("read",))
async def structure_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_STRUCTURE_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
