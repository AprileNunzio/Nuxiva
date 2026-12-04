import json

import eng_service
from agenti.agent.registry import tool

KINDS_SCHEDULE_CHECK = frozenset(['critical_path'])


@tool("schedule_check",
      "Calcola il percorso critico di un progetto: inizio, fine e margine di ogni attività, durata totale e confronto con la scadenza; rifiuta cicli e dipendenze inesistenti; le durate vanno dichiarate da chi lavora o da fonti citate",
      {"request": "JSON con kind critical_path, tasks lista di {id, days, after lista di id} e deadline_days facoltativo"},
      agent="pianificazione", effects=("read",))
async def schedule_check(request: str) -> str:
    try:
        return json.dumps(eng_service.check(request, KINDS_SCHEDULE_CHECK), ensure_ascii=False)
    except (ValueError, RuntimeError) as exc:
        return f"ERRORE {exc}"
