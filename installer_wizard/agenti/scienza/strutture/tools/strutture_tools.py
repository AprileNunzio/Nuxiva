import json

import eng_service
from agenti.agent.registry import tool

KINDS_CIVIL_CHECK = frozenset(['column_buckling', 'footing'])


@tool("civil_check",
      "Verifica con calcoli veri un pilastro (carico critico di Eulero, snellezza, coefficiente di sicurezza) o una fondazione (pressione sul terreno e scorrimento); la pressione ammissibile del terreno deve venire da una relazione geotecnica e le opere vere richiedono un ingegnere strutturista",
      {"request": "JSON con kind column_buckling (section, length_m, axial_n, modulus_gpa, yield_mpa, effective_length_factor) oppure footing (axial_n, width_m, length_m, allowable_kpa, horizontal_n, friction_coefficient)"},
      agent="strutture", effects=("read",))
async def civil_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_CIVIL_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
