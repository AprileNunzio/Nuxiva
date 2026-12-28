import time

from agenti.agent.registry import tool
from agenti.desktop import all_clear
from agenti.desktop import ownership
from agenti.tasks.timers import MAX_SECONDS, timers, visible_to


def _seconds(value) -> float:
    try:
        seconds = float(value)
    except (TypeError, ValueError) as exc:
        raise ValueError("durata non valida") from exc
    if not 1 <= seconds <= MAX_SECONDS:
        raise ValueError("la durata deve essere tra 1 secondo e 7 giorni")
    return seconds


@tool("set_timer", "avvia un timer con conto alla rovescia visibile sul display e suono alla fine: SOLO per durate relative come tra dieci minuti; per sveglie e orari come alle sette usa set_reminder",
      {"seconds": "durata in secondi", "label": "nome breve facoltativo, per esempio pasta o lavatrice"})
async def set_timer(seconds: float, label: str = "") -> str:
    item = timers.add(_seconds(seconds), label, owner=ownership.current())
    return f"timer «{item['label'] or 'senza nome'}» avviato per {int(item['end'] - item['start'])} secondi"


@tool("cancel_timer", "ferma uno o tutti i timer attivi", {"label": "nome del timer da fermare; vuoto per fermarli tutti"})
async def cancel_timer(label: str = "") -> str:
    return f"timer fermati: {timers.cancel(label, owner=ownership.current())}"


@tool("list_timers", "elenca i timer attivi con il tempo che manca", {})
async def list_timers() -> str:
    active, _ = timers.tick()
    mine = ownership.current()
    running = [t for t in active if not t["done"] and visible_to(t, mine)]
    if not running:
        all_clear.confirm("timers")
        return "nessun timer attivo"
    now = time.time()
    return "\n".join(f"- {t['label'] or 'senza nome'}: {int(t['end'] - now)} secondi" for t in running)
