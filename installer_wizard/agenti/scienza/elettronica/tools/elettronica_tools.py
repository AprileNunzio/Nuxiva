import json

import eng_service
from agenti.agent.registry import tool

KINDS_POWER_CHECK = frozenset(['power_budget'])
KINDS_THERMAL_CHECK = frozenset(['thermal'])


@tool("elec_power_check",
      "Verifica con calcoli veri il bilancio di potenza di un circuito: consumi medi e di picco, autonomia della batteria, fusibile consigliato; il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind power_budget, battery {voltage_v, capacity_ah, usable_pct, max_discharge_c}, loads [{voltage_v, current_a, duty, peak_current_a}], min_runtime_h"},
      agent="elettronica", effects=("read",))
async def elec_power_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_POWER_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"


@tool("thermal_check",
      "Verifica la temperatura raggiunta da un componente che dissipa potenza, dati le resistenze termiche e la temperatura ambiente; il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind thermal, power_w, ambient_c, rth_ja_c_w oppure rth_jc_c_w e rth_sa_c_w, max_temp_c"},
      agent="elettronica", effects=("read",))
async def thermal_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_THERMAL_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"


KINDS_CIRCUIT_CHECK = frozenset(['rc_filter', 'led_resistor', 'divider'])


@tool("circuit_check",
      "Verifica con calcoli veri un piccolo circuito: filtro RC (frequenza di taglio), resistenza per LED (valore e potenza) oppure partitore di tensione anche con carico; il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind rc_filter (r_ohm, c_f, target_hz), led_resistor (supply_v, led_v, led_ma, led_max_ma) oppure divider (vin_v, r1_ohm, r2_ohm, load_ohm, target_v)"},
      agent="elettronica", effects=("read",))
async def circuit_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_CIRCUIT_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
