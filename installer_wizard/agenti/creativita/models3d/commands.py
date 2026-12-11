import asyncio
import re

from agenti.desktop.desk import desk
from agenti.models3d import generator, library, voice
from agenti.tasks import commitments
from state import store

VERB = (r"(?!\w*at[oaie]\b)(?:cre[aiou]\w*|fa(?:i|mmi|resti|rebbe|re|rmi)|fammi|disegn\w*|modell\w*|gener\w*|progett\w*|costru\w*"
        r"|stamp\w*|realizz\w*|prepar\w*)")
CREATE = re.compile(r"\b" + VERB + r"\b(?:\s+(?:mi|me|ci|per\s+me|pure|subito|gentilmente|per\s+favore))*\s*"
                    r"(?:(?:una|uno|un|il|la|lo|dei|delle)\s+|un')?"
                    r"(modello\s+(3d\s+)?(di|del|della|dello)\s+(?:(?:una|uno|un)\s+|un')?)?(?P<what>.+?)\s*"
                    r"\b(in\s+3\s*d|3\s*d|tridimensional[ei]|in\s+tre\s+dimensioni)\b", re.I)
CREATE_MODEL = re.compile(r"\b" + VERB + r"\b(?:\s+(?:mi|me|ci))*\s+(un|il)\s+modello\s+(3d|tridimensionale|cad|parametrico)\s+(di|del|della)\s+"
                          r"(?:(?:una|uno|un)\s+|un')?(?P<what>.+)$", re.I)
CREATE_CAD = re.compile(
    r"(?:\b(?:usa(?:re)?|apri(?:re)?|avvia(?:re)?|utilizza(?:re)?)\s+(?:il\s+|lo\s+|la\s+)?(?:cad|freecad|openscad)\b"
    r".{0,40}?\b" + VERB + r"\b(?:\s+(?:mi|me|ci|per\s+me|pure|subito|gentilmente|per\s+favore))*\s*"
    r"(?:(?:una|uno|un|il|la|lo|dei|delle)\s+|un')?(?P<what>.+?)[.?!]*$"
    r"|\b" + VERB + r"\b(?:\s+(?:mi|me|ci|per\s+me|pure|subito|gentilmente|per\s+favore))*\s*"
    r"(?:(?:al|col|con\s+il|in)\s+(?:cad|freecad|openscad)\s+)?"
    r"(?:(?:una|uno|un|il|la|lo|dei|delle)\s+|un')?(?P<what_alt>.+?)\s+"
    r"(?:(?:al|col|con\s+il|in)\s+(?:cad|freecad|openscad)\b|in\s+formato\s+(?:stl|step|obj|glb|cad)\b))", re.I)
SHOW = re.compile(r"\b(mostra|mostrami|apri|aprimi|fammi vedere|visualizza|riapri)\b\s*(il|la|lo|l')?\s*"
                  r"(modello|file|oggetto)?\s*(3d\s+)?(?P<what>.*)$", re.I)
CLOSE = re.compile(r"\b(chiudi|nascondi|togli)\b.*\b(modello|visualizzatore|3d|oggetto)\b", re.I)
LIST = re.compile(r"\b(quali|che)\s+modelli\s+(3d\s+)?(hai|ci sono|abbiamo)\b|\belenca\b.*\bmodelli\b", re.I)
HOLOGRAM = re.compile(r"\b(?:mostr\w*|cre\w*|gener\w*|proiett\w*)\s+(?:mi\s+)?(?:l\s*['’]?\s*|un\s+)?ologramma\s+(?:3d\s+)?(?:di|del|della|dello)\s+(?:(?:una|uno|un)\s+|un['’]?)?(?P<what>.+?)[.?!]*$", re.I)
UPGRADE_PBR = re.compile(r"\b(?:ora\s+)?(?:rendil[oa]|fall[oa]|trasformal[oa]|passa\s+a)\s+.*\b(?:realistic[oa]|fotorealistic[oa]|pbr|sfumatur\w*|gta)\b", re.I)
UPGRADE_3D = re.compile(r"\b(?:ora\s+)?(?:rendil[oa]|fall[oa]|trasformal[oa])\s+(?:in\s+)?(?:3\s*d|tridimensional[ei]|solid[oa])\b", re.I)


STAGES = {"design": "Progetto le forme", "geometry": "Costruisco la geometria", "export": "Esporto GLB, STL e OBJ"}


def _work(subject: str, prompt: str):
    async def work(progress) -> dict:
        from agenti.brain.priority import ASSIST, scheduler
        progress("design", 0.1)
        with scheduler.background(ASSIST):
            title, parts, how = await generator.design(prompt)
        progress("geometry", 0.6)
        meta = library.create(title, "ai", {"parts": parts, "how": how, "prompt": prompt[:200]})
        meta = await asyncio.to_thread(generator.render, meta)
        progress("export", 0.9)
        meta = await asyncio.to_thread(library.export, meta)
        store.event("INFO", f"Modello 3D creato: {meta['title']} ({len(meta.get('parts', []))} parti)", "models3d")
        text = f"Ecco {meta['title']} in 3D. Puoi ruotarlo e scaricarlo in GLB, STL o OBJ."
        return {"summary": text,
                "result": {"widget": "viewer_3d", "data": library.view(meta), "key": f"model:{meta['id']}",
                           "app": "models3d", "payload": {"model": meta["id"]}},
                "offer": {"question": f"{meta['title']} è pronto in 3D. Vuoi aprirlo, modificarlo o parlarne?",
                          "actions": [{"id": "open", "label": "open"}, {"id": "talk", "label": "talk"}]}}
    return work


def _build(subject: str, details: str = "") -> str:
    prompt = f"{subject} ({details})" if details else subject
    return commitments.promise("model3d", subject[:80], "models3d", _work(subject, prompt), STAGES, detail=prompt)


def recognizes(text: str) -> bool:
    if not isinstance(text, str) or len(text) > 1000:
        return False
    from agenti.agency import commands as agency_commands
    if agency_commands.recognizes(text):
        return False
    return bool(CREATE_MODEL.search(text) or CREATE.search(text) or CREATE_CAD.search(text)
                or HOLOGRAM.search(text) or CLOSE.search(text) or LIST.search(text))


async def answer(text: str) -> tuple[str, dict]:
    if h := HOLOGRAM.search(text):
        from agenti.hands.holo import commands as holo
        subject = h.group("what").strip()
        ui = holo.start(subject, holo.initial_mode(text, "it"), "it")
        return holo.say("it", "particles", subject=subject), {"mode": "face", **ui}
    if UPGRADE_PBR.search(text) or UPGRADE_3D.search(text):
        from agenti.hands.holo import commands as holo
        held = await holo.answer(holo.vocab("it")["commands"]["realistic"][0], "it")
        if held is not None:
            return held["reply"], held["ui"]
    try:
        return voice.answer(text)
    except LookupError:
        pass
    m = CREATE_MODEL.search(text) or CREATE.search(text) or CREATE_CAD.search(text)
    if m:
        raw_what = (m.groupdict().get("what") or m.groupdict().get("what_alt") or "").strip()
        subject = re.sub(r"[.?!]+$", "", raw_what).strip()
        if subject:
            _build(subject, re.sub(r"^(?:in\s+3\s*d|3\s*d)\s*", "", text[m.end():], flags=re.I).strip(" .?!,")[:120])
            return (f"Ho avviato la progettazione di {subject} in 3D/CAD: segui l'avanzamento tra le attività in corso. "
                    "Te lo mostro appena è pronto, anche se nel frattempo parliamo d'altro."), {"mode": "face"}
    if CLOSE.search(text):
        desk.hide("viewer_3d")
        return "Chiuso.", {"mode": "face"}
    if LIST.search(text):
        names = [m["title"] for m in library.listing()[:8]]
        if not names:
            return "Non ho ancora nessun modello 3D: chiedimi di crearne uno, per esempio «creami un martello in 3D».", {"mode": "face"}
        return "Ho questi modelli 3D: " + ", ".join(names) + ".", {"mode": "face"}
    s = SHOW.search(text)
    if s and re.search(r"\b(3d|modell|file|oggett)", text, re.I):
        meta = library.find(s.group("what") or "") or (library.listing() or [None])[0]
        if meta:
            library.show(meta)
            return f"Ecco {meta['title']}.", {"mode": "face"}
    raise LookupError

