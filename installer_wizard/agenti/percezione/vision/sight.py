import re

from state import store

from agenti.brain import sight as seeing
from agenti.brain.llm import BrainUnavailable
from agenti.locale import prompts
from agenti.vision import describe, repair, stills
from agenti.vision.proxy import frame

HELD = re.compile(r"\bcosa (?:ho|tengo|sto tenendo) in mano\b|\b(?:che )?cos'?è quest[oa]\b|\bche (?:oggetto|cosa) è\b"
                  r"|\briconosci (?:quest[oa]|l'oggetto|quest'oggetto)\b|\bcosa ti (?:sto )?mostr|\bguarda quest[oa]\b", re.I)
READ = re.compile(r"\bleggi(?:mi)? (?:cosa c'è scritto|il testo|l'etichetta|questo foglio|questa etichetta|questo)\b"
                  r"|\bcosa c'è scritto\b", re.I)
SCENE = re.compile(r"\bdescrivi (?:la stanza|la scena|cosa vedi|quello che vedi)\b|\bcosa c'è (?:intorno|nella stanza)\b"
                   r"|\bcosa (?:vedi|vede|stai vedendo|riesci a vedere)\b|\bche cosa vedi\b"
                   r"|\bcosa succede (?:nella stanza|in casa|qui)\b", re.I)
NEED_BRAIN = ("Per riconoscere qualsiasi oggetto mi serve un cervello che vede le immagini: aggiungi nel Cervello "
              "un servizio cloud come GPT-4o, Claude o Gemini, oppure un modello locale come llava.")
HELD_PROMPT = (
    "Look at the webcam photo. Identify the object the person is holding or showing to the camera (if none, "
    "the most prominent object). Answer ONLY with JSON: {\"object\": short name, "
    "\"description\": one or two natural sentences to read aloud, \"details\": [at most 5 useful facts, "
    "e.g. brand, model, nutrition values, usage instructions, warnings], \"box\": [x, y, width, height] "
    "normalized between 0 and 1 of the object, \"kind\": one of food, book, device, medicine, plant, product, "
    "document, tool, other}.")
READ_PROMPT = ("Read and transcribe faithfully the text visible in the image (label, sheet, screen). Answer ONLY with JSON: "
               "{\"text\": transcribed text, \"summary\": one-sentence summary, \"box\": [x, y, width, height] normalized "
               "area of the text}.")


def _local_objects() -> list[dict]:
    return [o for o in store.presence.get("objects", []) if not o.get("scenery")]


def annotated(sid: str, title: str, boxes: list[dict], caption: str = "") -> dict:
    return {"type": "annotated", "title": title, "src": stills.url(sid), "boxes": boxes, "caption": caption}


def _local_held() -> tuple[list[str], dict]:
    objects = _local_objects()
    held = [o for o in objects if o.get("held")] or objects
    if not held:
        raise LookupError
    names = list(dict.fromkeys(o["label"] for o in held))
    boxes = [{"box": stills.pixel_box(o["box"]), "label": o["label"], "tone": "ok"} for o in held[:5]]
    return names, {"boxes": [b for b in boxes if b["box"]]}


async def _still() -> tuple[bytes, str]:
    jpeg = await frame()
    if not jpeg:
        raise ValueError("La webcam non è disponibile in questo momento.")
    return jpeg, stills.keep(jpeg)


async def held(text: str) -> tuple[str, dict]:
    jpeg, sid = await _still()
    try:
        data, model = await seeing.look(jpeg, prompts.compose(HELD_PROMPT), as_json=True, max_tokens=600)
    except BrainUnavailable:
        try:
            names, extra = _local_held()
        except LookupError:
            return f"Non riesco a riconoscerlo con i miei occhi locali. {NEED_BRAIN}", {"mode": "face"}
        speech = f"Mi sembra {' e '.join(names[:3])}. Per dettagli più precisi: {NEED_BRAIN}"
        return speech, {"mode": "focus", "title": "Cosa ha in mano", "subtitle": "Riconoscimento locale",
                        "panels": [annotated(sid, "Webcam", extra["boxes"], ", ".join(names))]}
    name = str(data.get("object") or "oggetto")[:60]
    box = stills.norm_box(data.get("box") or [])
    details = [str(d)[:160] for d in (data.get("details") or [])][:5]
    panels = [annotated(sid, "Webcam", [{"box": box, "label": name, "tone": "ok"}] if box else [], name)]
    if details:
        panels.append({"type": "list", "title": "Informazioni utili",
                       "items": [{"label": d, "value": "", "status": ""} for d in details]})
    return (str(data.get("description") or f"È {name}.")[:500],
            {"mode": "focus", "title": name.capitalize(), "subtitle": f"Riconosciuto con {model}", "panels": panels})


async def read(text: str) -> tuple[str, dict]:
    jpeg, sid = await _still()
    try:
        data, model = await seeing.look(jpeg, prompts.compose(READ_PROMPT), as_json=True, max_tokens=1200)
    except BrainUnavailable:
        return f"Per leggere testi dalla webcam: {NEED_BRAIN}", {"mode": "face"}
    body = str(data.get("text") or "").strip()[:3000]
    if not body:
        return "Non vedo testo leggibile: avvicinalo alla webcam e tienilo fermo.", {"mode": "face"}
    box = stills.norm_box(data.get("box") or [])
    return body[:600], {"mode": "focus", "title": "Testo letto", "subtitle": f"Letto con {model}",
                        "panels": [annotated(sid, "Webcam", [{"box": box, "label": "testo", "tone": "info"}] if box else []),
                                   {"type": "text", "title": str(data.get("summary") or "Trascrizione")[:120], "body": body}]}


async def answer(text: str) -> tuple[str, dict]:
    if repair.wants(text):
        return await repair.step(text)
    if READ.search(text):
        return await read(text)
    if HELD.search(text):
        return await held(text)
    if SCENE.search(text):
        return await describe.answer(text)
    raise LookupError
