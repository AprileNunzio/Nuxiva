import json

from tasks import background

from agenti.agent.registry import tool
from agenti.hands.holo import capture


@tool("holo_look",
      "guarda con la webcam l'oggetto che la persona tiene in mano e dice cos'è, con il grado di certezza e ciò che non si capisce; non salva l'immagine",
      {"lang": "lingua della risposta: it, en, fr o es"},
      agent="hands", effects=("read", "send_external"))
async def holo_look(lang: str = "it") -> str:
    try:
        seen = await capture.look(await capture.grab(), lang)
        return capture.describe(seen)
    except (ValueError, RuntimeError, OSError) as exc:
        return f"ERRORE {exc}"


@tool("holo_recreate",
      "ricrea come prototipo olografico l'ultimo oggetto riconosciuto con holo_look: l'esterno fedele a ciò che si è visto, gli interni come ipotesi dichiarate",
      {"lang": "lingua delle etichette: it, en, fr o es"},
      agent="hands", effects=("write",))
async def holo_recreate(lang: str = "it") -> str:
    try:
        return json.dumps(capture.recreate(lang, background), ensure_ascii=False)
    except ValueError as exc:
        return f"ERRORE {exc}"
