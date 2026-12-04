import json

import eng_service
from agenti.agent.registry import tool

KINDS_ENERGY_CHECK = frozenset(['pv_system'])


@tool("energy_check",
      "Dimensiona un impianto fotovoltaico con accumulo: potenza del campo, numero di pannelli, capacità e amperora della batteria, potenza dell'inverter; le ore di sole vanno citate da una fonte per il sito reale; il risultato dichiara ipotesi e limiti",
      {"request": "JSON con kind pv_system, daily_kwh, peak_sun_hours, panel_wp, peak_load_w e facoltativi system_losses, autonomy_days, depth_of_discharge, battery_voltage_v, inverter_margin, max_panels"},
      agent="energia", effects=("read",))
async def energy_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_ENERGY_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
