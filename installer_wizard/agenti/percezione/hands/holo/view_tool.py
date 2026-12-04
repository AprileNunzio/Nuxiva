import json

from agenti.agent.registry import tool
from agenti.hands.holo import commands
from agenti.hands.holo.session import MODES, VIEW, session

LANGS = ("it", "en", "fr", "es")
SUBJECT_MAX = 64


def _lang(value: str) -> str:
    return value if value in LANGS else "it"


@tool("holo_show",
      "mostra sul display l'oggetto o il concetto richiesto come ologramma 3D interattivo, scegliendo da solo se usare un modello pronto, una scena esatta o disegnarlo",
      {"subject": "cosa mostrare, con le parole della persona", "mode": "particles, realistic o anatomy", "lang": "it, en, fr o es"},
      agent="hands", effects=("write",))
async def holo_show(subject: str, mode: str = "realistic", lang: str = "it") -> str:
    clean = " ".join(str(subject).split())[:SUBJECT_MAX]
    if not clean:
        return "ERRORE holo_bad_subject"
    if mode not in MODES:
        return "ERRORE holo_bad_mode"
    return json.dumps(commands.start(clean, mode, _lang(lang)).get("holo", {}), ensure_ascii=False)


@tool("holo_view",
      "muove la vista dell'ologramma mostrato: ingrandisci, riduci, ruota, separa le parti, ricomponi, anima, ferma o riporta alla posizione iniziale",
      {"command": "zoom_in, zoom_out, rotate_left, rotate_right, rotate_up, rotate_down, reset, explode, collapse, animate o still"},
      agent="hands", effects=("write",))
async def holo_view(command: str) -> str:
    if command not in VIEW:
        return "ERRORE holo_bad_command"
    if not session.active():
        return "ERRORE holo_no_scene"
    session.command(command)
    return json.dumps(session.brief(), ensure_ascii=False)


@tool("holo_mode",
      "cambia il modo dell'ologramma mostrato: particelle, realistico o anatomia con gli strati interni",
      {"mode": "particles, realistic o anatomy"},
      agent="hands", effects=("write",))
async def holo_mode(mode: str) -> str:
    if mode not in MODES:
        return "ERRORE holo_bad_mode"
    if not session.active():
        return "ERRORE holo_no_scene"
    session.set_mode(mode)
    return json.dumps(session.brief(), ensure_ascii=False)
