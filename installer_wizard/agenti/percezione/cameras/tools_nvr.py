from functools import partial

from agenti.agent.registry import tool
from agenti.brain import sight
from agenti.brain.llm import BrainUnavailable
from agenti.cameras import live, nvr_engine, options
from agenti.cameras.ptz import ptz
from agenti.cameras.cameras import cameras
from agenti.agent.tools_cameras import pick

nvr = partial(tool, agent="cameras")

DIRECTIONS = {
    "su": (0.0, 1.0, 0.0), "giu": (0.0, -1.0, 0.0), "giù": (0.0, -1.0, 0.0),
    "sinistra": (-1.0, 0.0, 0.0), "destra": (1.0, 0.0, 0.0),
    "zoom_avanti": (0.0, 0.0, 1.0), "zoom_indietro": (0.0, 0.0, -1.0),
}
LOOK = ("Descrivi in italiano, in due o tre frasi concrete, cosa si vede ora in questa immagine di telecamera: persone (senza "
        "indovinare identità), oggetti, veicoli, pacchi, animali, e qualsiasi situazione insolita.")
ENGINE = {"nvrd": "motore nativo", "legacy": "registratore integrato"}


def registry_id(row: dict) -> str:
    return str(row["id"]).removeprefix("c-")


def registered(name: str) -> dict:
    row = pick(name, live.listing())
    cid = registry_id(row)
    if cid not in cameras.items:
        raise ValueError("questa sorgente non è una telecamera registrata")
    return cameras.items[cid]


@nvr("nvr_status", "stato del sistema di registrazione delle telecamere: motore, hardware rilevato, telecamere che registrano e spazio", {})
async def nvr_status() -> str:
    data = nvr_engine.overview()
    plan = data["hardware"].get("plan", {})
    lines = [f"motore: {ENGINE[data['engine']]}, {'attivo' if data['running'] or data['engine'] == 'legacy' else 'fermo'}"]
    if plan:
        lines.append(f"hardware: IA {plan['ai']}, fino a {plan['max_record_streams']} registrazioni e {plan['max_live_streams']} dirette, "
                     f"spazio libero {plan['storage_free_mb'] // 1024} GB")
    lines += [f"- {c['name']}: {'registra' if c['recording'] else 'non registra'} ({c['engine']})" for c in data["cameras"]]
    return "\n".join(lines)


@nvr("camera_ptz", "muove una telecamera orientabile: su, giu, sinistra, destra, zoom_avanti, zoom_indietro, stop, oppure va a un preset",
     {"name": "nome della telecamera", "action": "su, giu, sinistra, destra, zoom_avanti, zoom_indietro, stop o preset", "preset": "numero o nome del preset (solo con action preset)"})
async def camera_ptz(name: str = "", action: str = "stop", preset: str = "") -> str:
    cam = registered(name)
    word = action.strip().lower()
    if word == "stop":
        result = ptz.stop(cam["id"])
    elif word == "preset":
        result = ptz.goto_preset(cam["id"], preset)
    elif word in DIRECTIONS:
        pan, tilt, zoom = DIRECTIONS[word]
        result = ptz.move(cam["id"], pan, tilt, zoom)
    else:
        raise ValueError("azione non valida: " + ", ".join(DIRECTIONS) + ", stop, preset")
    if not result.get("ok"):
        raise ValueError(f"movimento non riuscito: {result.get('error', 'errore')}")
    return f"{cam['name']}: {word} eseguito"


@nvr("camera_recording", "attiva o ferma la registrazione di una telecamera", {"name": "nome della telecamera", "on": "true per registrare, false per fermare"})
async def camera_recording(name: str = "", on="true") -> str:
    cam = registered(name)
    state = str(on).lower() != "false"
    cameras.update(cam["id"], {"record": state})
    return f"registrazione {'attivata' if state else 'fermata'} su {cam['name']}"


@nvr("camera_retention", "imposta per quanti minuti conservare le registrazioni di una telecamera (5, 15 o 60)", {"name": "nome della telecamera", "minutes": "5, 15 o 60"})
async def camera_retention(name: str = "", minutes: int = 15) -> str:
    cam = registered(name)
    if int(minutes) not in (5, 15, 60):
        raise ValueError("scegli 5, 15 o 60 minuti")
    cameras.update(cam["id"], {"retention_min": int(minutes)})
    return f"{cam['name']}: conservazione {int(minutes)} minuti"


@nvr("camera_look", "guarda adesso cosa vede una telecamera e lo racconta, per rispondere a domande come c'è un pacco, c'è qualcuno in giardino",
     {"name": "nome della telecamera", "question": "cosa vuoi sapere (facoltativo)"})
async def camera_look(name: str = "", question: str = "") -> str:
    row = pick(name, live.listing())
    frame = await live.snapshot_bytes(row)
    if not frame:
        raise ValueError(f"{row['name']} non risponde")
    prompt = f"{LOOK} Domanda dell'utente: {question.strip()[:300]}" if question.strip() else LOOK
    try:
        text, _ = await sight.look(frame, prompt, as_json=False, max_tokens=300)
    except BrainUnavailable:
        raise ValueError("serve un modello che vede le immagini: aggiungilo nel Cervello")
    return f"{row['name']}: {str(text).strip()}"


@nvr("camera_privacy", "mostra o nasconde una telecamera nelle viste", {"name": "nome della telecamera", "hidden": "true per nasconderla, false per mostrarla"})
async def camera_privacy(name: str = "", hidden="true") -> str:
    row = pick(name, live.listing())
    flag = str(hidden).lower() != "false"
    options.put(row["id"], {"hidden": flag})
    return f"{row['name']}: {'nascosta' if flag else 'visibile'}"
