import json

import eng_service
from agenti.agent.registry import tool

KINDS_MCU_CHECK = frozenset(['mcu_gpio'])


@tool("mcu_check",
      "Verifica con regole vere l'assegnazione dei pin di un ESP32: pin inesistenti o riservati, solo ingresso, di avvio, conflitti radio e correnti; il risultato dice sempre cosa è calcolato, con unità e ipotesi",
      {"request": "JSON con kind mcu_gpio, wifi, pins [{gpio, use, current_ma}]"},
      agent="firmware", effects=("read",))
async def mcu_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_MCU_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
