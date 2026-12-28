from datetime import datetime

from agenti.agent.registry import tool
from agenti.desktop import all_clear
from agenti.authz.principal import acting
from agenti.tasks.reminders import parse_when, reminders


@tool("set_reminder", "salva un promemoria o una sveglia a un orario preciso, per esempio domani alle 7: compare sul display un'ora prima con il conto alla rovescia e suona all'ora giusta",
      {"text": "cosa ricordare, per esempio andare dal cliente", "when": "data e ora ISO 8601 oppure HH:MM, oppure a parole come domani alle 9",
       "where": "luogo facoltativo"})
async def set_reminder(text: str, when: str, where: str = "") -> str:
    item = reminders.add(text, parse_when(when), owner=acting().slug or "", where=where)
    return f"promemoria «{item['text']}» per {datetime.fromtimestamp(item['at']):%d/%m alle %H:%M}"


@tool("cancel_reminder", "cancella un promemoria", {"text": "parole del promemoria da cancellare"})
async def cancel_reminder(text: str) -> str:
    return f"promemoria cancellati: {reminders.cancel(text)}"


@tool("list_reminders", "elenca i promemoria dei prossimi sette giorni", {})
async def list_reminders() -> str:
    items = reminders.upcoming()
    if not items:
        all_clear.confirm("reminders")
        return "nessun promemoria nei prossimi sette giorni"
    return "\n".join(f"- {datetime.fromtimestamp(r['at']):%d/%m %H:%M} {r['text']}" for r in items)
