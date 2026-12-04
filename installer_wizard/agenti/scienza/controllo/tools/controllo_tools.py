import json

import eng_service
from agenti.agent.registry import tool

KINDS_CONTROL_CHECK = frozenset(['pid_loop', 'sensor_chain'])


@tool("control_check",
      "Verifica con simulazione e calcoli veri un anello di controllo PID (sovraelongazione, tempo di assestamento, divergenza, saturazione) o la catena di un sensore (bit effettivi, risoluzione, campionamento); il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind pid_loop (plant_gain, plant_tau_s, delay_s, kp, ki, kd, horizon_s, output_limit) oppure sensor_chain (span, resolution_needed, adc_bits, sample_rate_hz, signal_bandwidth_hz, noise_rms)"},
      agent="controllo", effects=("read",))
async def control_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_CONTROL_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
