import asyncio
import time
from functools import partial

from agenti.agent.registry import tool
from agenti.brain import sight
from agenti.brain.llm import BrainUnavailable
from agenti.cameras import diary, live, nvr_engine, options, ptz_native, scene
from agenti.cameras.ptz import ptz
from agenti.cameras import cameras as cameras_module
from agenti.cameras.cameras import cameras
from agenti.agent.tools_cameras import pick
from agenti.nvr import argo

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


@nvr("camera_retention", "imposta per quanti minuti conservare le registrazioni continue di una telecamera (5, 15, 60, 240, 1440, 4320, 10080 o 43200)", {"name": "nome della telecamera", "minutes": "minuti di conservazione"})
async def camera_retention(name: str = "", minutes: int = 15) -> str:
    cam = registered(name)
    if int(minutes) not in cameras_module.RETENTIONS:
        raise ValueError("scegli tra " + ", ".join(str(m) for m in cameras_module.RETENTIONS) + " minuti")
    cameras.update(cam["id"], {"retention_min": int(minutes)})
    return f"{cam['name']}: conservazione {int(minutes)} minuti"


@nvr("camera_look", "guarda adesso cosa vede una telecamera e lo descrive, per rispondere a domande come c'è un pacco o c'è qualcuno in giardino",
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


@nvr("camera_arm", "imposta la modalità di allarme delle telecamere: disarmed (spento), home (in casa), away (fuori casa), night (notte)", {"mode": "disarmed, home, away o night"})
async def camera_arm(mode: str = "away") -> str:
    word = mode.strip().lower()
    try:
        scene.set_mode(word)
    except scene.SceneError:
        raise ValueError("modalità non valida: " + ", ".join(scene.MODES))
    return f"allarme telecamere: {word}"


@nvr("camera_alert", "crea un avviso: quando una telecamera vede una persona, un pacco, un veicolo, un animale, un movimento o un rumore ti avvisa; con empty_only solo se la casa è vuota",
     {"kind": "person, package, vehicle, animal, motion, face, plate, sound o object", "name": "telecamera (vuoto = tutte)", "text": "testo dell'avviso, può usare {camera} {label} {room}",
      "empty_only": "true per avvisare solo se non c'è nessuno in casa", "cooldown_s": "secondi minimi tra due avvisi"})
async def camera_alert(kind: str = "person", name: str = "", text: str = "", empty_only="false", cooldown_s: int = 60) -> str:
    word = kind.strip().lower()
    if word not in scene.KINDS:
        raise ValueError("tipo non valido: " + ", ".join(scene.KINDS))
    row = pick(name, live.listing()) if name.strip() else None
    camera = scene.slug(row["id"]) if row else ""
    rule_id = scene.slug(f"{word}-{camera or 'tutte'}")
    empty = str(empty_only).lower() == "true"
    rule = {"id": rule_id, "name": f"{word} {row['name'] if row else 'tutte le telecamere'}"[:80], "enabled": True, "kinds": [word],
            "cameras": [camera] if camera else [], "rooms": [], "zones": [], "labels": [], "min_confidence": 0.5, "modes": [],
            "occupancy": "empty" if empty else "any", "window": None, "cooldown_s": max(0, min(86400, int(cooldown_s))),
            "actions": [{"type": "notify", "text": (text.strip() or "{label} su {camera}")[:400]}]}
    rules = [r for r in scene.load()["rules"] if r.get("id") != rule_id] + [rule]
    try:
        scene.set_rules(rules)
    except scene.SceneError as exc:
        raise ValueError(f"avviso non creato: {exc.code}")
    mode = scene.load()["mode"]
    hint = " L'allarme è disarmato: attivalo con camera_arm." if mode == "disarmed" else ""
    return f"avviso creato: {rule['name']}.{hint}"


@nvr("camera_preset", "gestisce le posizioni salvate di una telecamera orientabile: elenca, salva la posizione attuale con un nome, oppure ci va",
     {"name": "nome della telecamera", "action": "list, save o goto", "preset": "nome della posizione (per save e goto)"})
async def camera_preset(name: str = "", action: str = "list", preset: str = "") -> str:
    cam = registered(name)
    if not ptz_native.available():
        raise ValueError("il controllo avanzato delle telecamere non è installato")
    word = action.strip().lower()
    if word == "list":
        rows = ptz_native.presets(cam)
        return "\n".join(f"- {r['name']}" for r in rows) or f"{cam['name']}: nessuna posizione salvata"
    if word == "save":
        result = ptz_native.run(cam, {"op": "set_preset", "name": preset.strip()})
        if not result["ok"]:
            raise ValueError(f"posizione non salvata: {result['error']}")
        return f"{cam['name']}: posizione «{preset.strip()}» salvata"
    if word == "goto":
        token = ptz_native.resolve_preset(cam, preset)
        if not token:
            raise ValueError("posizione sconosciuta: usa action list per vedere quelle salvate")
        result = ptz_native.run(cam, {"op": "goto", "preset": token})
        if not result["ok"]:
            raise ValueError(f"movimento non riuscito: {result['error']}")
        return f"{cam['name']}: vado a «{preset.strip()}»"
    raise ValueError("azione non valida: list, save, goto")


AREAS = {
    "tutta": [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    "sinistra": [[0.0, 0.0], [0.5, 0.0], [0.5, 1.0], [0.0, 1.0]],
    "destra": [[0.5, 0.0], [1.0, 0.0], [1.0, 1.0], [0.5, 1.0]],
    "centro": [[0.25, 0.0], [0.75, 0.0], [0.75, 1.0], [0.25, 1.0]],
    "basso": [[0.0, 0.5], [1.0, 0.5], [1.0, 1.0], [0.0, 1.0]],
}


@nvr("camera_zone", "indica dove sta il campanello o il cancello nell'immagine di una telecamera: quando qualcuno si avvicina o un'auto si ferma Nuxiva apre da solo il widget; area: tutta, sinistra, destra, centro, basso, oppure nessuna per toglierla",
     {"name": "nome della telecamera", "target": "campanello o cancello", "area": "tutta, sinistra, destra, centro, basso o nessuna", "auto_widget": "true per aprire da solo il widget"})
async def camera_zone(name: str = "", target: str = "campanello", area: str = "tutta", auto_widget="true") -> str:
    row = pick(name, live.listing())
    word = area.strip().lower()
    key = "gate_zone" if target.strip().lower() in ("cancello", "gate", "auto") else "visitor_zone"
    if word == "nessuna":
        polygon = []
    elif word in AREAS:
        polygon = AREAS[word]
    else:
        raise ValueError("area non valida: " + ", ".join(AREAS) + ", nessuna")
    options.put(row["id"], {key: polygon, "auto_widget": str(auto_widget).lower() != "false"})
    return f"{row['name']}: {'campanello' if key == 'visitor_zone' else 'cancello'} {'rimosso' if not polygon else 'impostato (' + word + ')'}"


MASKS = {
    "sinistra": [[0.0, 0.0, 0.5, 1.0]],
    "destra": [[0.5, 0.0, 0.5, 1.0]],
    "centro": [[0.25, 0.0, 0.5, 1.0]],
    "alto": [[0.0, 0.0, 1.0, 0.5]],
    "basso": [[0.0, 0.5, 1.0, 0.5]],
}


@nvr("camera_mask", "oscura per sempre una parte dell'immagine nelle registrazioni di una telecamera, per esempio la finestra di un vicino; area: sinistra, destra, centro, alto, basso, oppure nessuna per toglierla",
     {"name": "nome della telecamera", "area": "sinistra, destra, centro, alto, basso o nessuna"})
async def camera_mask(name: str = "", area: str = "nessuna") -> str:
    row = pick(name, live.listing())
    word = area.strip().lower()
    if word == "nessuna":
        rects = []
    elif word in MASKS:
        rects = MASKS[word]
    else:
        raise ValueError("area non valida: " + ", ".join(MASKS) + ", nessuna")
    options.put(row["id"], {"privacy_masks": rects})
    return f"{row['name']}: {'oscuramento rimosso' if not rects else 'zona oscurata nelle registrazioni (' + word + ')'}"


@nvr("camera_tune", "applica alla telecamera le impostazioni consigliate di bitrate e fotogrammi, leggendole dalla telecamera stessa; con solo_anteprima=true mostra cosa cambierebbe senza modificare nulla",
     {"name": "nome della telecamera", "solo_anteprima": "true per vedere le modifiche senza applicarle"})
async def camera_tune(name: str = "", solo_anteprima="false") -> str:
    from agenti.cameras import tune
    row = pick(name, live.listing())
    if row["kind"] != "ip":
        raise ValueError("solo per le telecamere di rete")
    try:
        data = await asyncio.to_thread(tune.run, row["id"][2:], str(solo_anteprima).lower() == "true")
    except tune.TuneError as exc:
        raise ValueError(f"{row['name']}: impostazioni non applicabili ({exc.code})") from exc
    if not data["changes"]:
        return f"{row['name']}: le impostazioni sono già ottimali"
    lines = [f"- flusso {p}: " + ", ".join(f"{k}={v}" for k, v in c.items()) for p, c in data["changes"].items()]
    done = "anteprima, nulla è stato modificato" if not data["applied"] else "applicate: " + str(sum(1 for a in data["applied"] if "error" not in a)) + " su " + str(len(data["applied"]))
    return f"{row['name']} ({done})\n" + "\n".join(lines)


SETTINGS = {
    "modalita": ("record_mode", {"eventi": "events", "evento": "events", "continua": "continuous", "continuo": "continuous"}),
    "movimento": ("motion", None),
    "ascolto_pianto": ("listen", None),
    "trascrizione_video": ("diary", None),
    "trascrizione_audio": ("audio_transcript", None),
    "apertura_widget": ("auto_widget", None),
    "foto_al_movimento": ("photo_on_motion", None),
    "sensibilita": ("sensitivity", "int"),
}


@nvr("camera_config", "cambia un'impostazione di una telecamera: modalita (eventi o continua), movimento, ascolto_pianto, trascrizione_video, trascrizione_audio, apertura_widget, foto_al_movimento, sensibilita (1-10), audio (registrare l'audio), rilevatore_<tipo> per accendere o spegnere un rilevatore",
     {"name": "nome della telecamera", "setting": "impostazione da cambiare", "value": "eventi, continua, true, false oppure un numero"})
async def camera_config(name: str = "", setting: str = "", value="true") -> str:
    from agenti.cameras import profile
    row = pick(name, live.listing())
    key = str(setting).strip().lower()
    word = str(value).strip().lower()
    flag = word not in ("false", "no", "off", "0", "spento", "spenta")
    if key == "audio":
        body = {"audio": {"record": flag}}
    elif key.startswith("rilevatore_") and key[11:] in options.DETECTORS:
        current = set(options.get(row["id"])["detectors"])
        current.add(key[11:]) if flag else current.discard(key[11:])
        body = {"options": {"detectors": sorted(current)}}
    elif key in SETTINGS:
        field, mapping = SETTINGS[key]
        if mapping == "int":
            body = {"options": {field: int(word)}}
        elif mapping:
            if word not in mapping:
                raise ValueError("valore non valido: " + ", ".join(sorted(set(mapping))))
            body = {"options": {field: mapping[word]}}
        else:
            body = {"options": {field: flag}}
    else:
        raise ValueError("impostazione non valida: " + ", ".join([*SETTINGS, "audio", "rilevatore_<tipo>"]))
    await asyncio.to_thread(profile.write, row["id"], body)
    return f"{row['name']}: {key} impostato su {word}"


@nvr("camera_diary", "cerca nel diario di ciò che le telecamere hanno visto, trascritto a ogni evento (per esempio chi è passato, quali auto, che targa, un pacco)",
     {"question": "parole da cercare, per esempio targa o pacco o persona con giacca rossa", "name": "telecamera (vuoto = tutte)", "hours": "quante ore indietro guardare (default 24)"})
async def camera_diary(question: str = "", name: str = "", hours: float = 24) -> str:
    rows = diary.search(question, float(hours or 24), name.strip())
    if not rows:
        return "nessuna annotazione trovata nel diario delle telecamere"
    import time
    return "\n".join(f"- {time.strftime('%d/%m %H:%M', time.localtime(r['at']))} {r['camera']}: {r['text']}" for r in rows)


@nvr("nvr_cerca_eventi", "cerca negli eventi registrati dall'NVR con una frase come «persona ieri» o «auto oggi»; restituisce solo etichetta, telecamera e orario, mai immagini", {"query": "frase di ricerca", "limit": "quanti risultati al massimo (1-50)"})
async def nvr_cerca_eventi(query: str = "", limit: int = 10) -> str:
    try:
        hits = await asyncio.to_thread(argo.search, query, max(1, min(50, int(limit))), 0)
    except (argo.ArgoError, ValueError) as exc:
        return f"ricerca non riuscita: {getattr(exc, 'code', 'nvr.search.invalid')}"
    if not hits:
        return "nessun evento trovato"
    return "\n".join(f"- {h['event']['label']} su {h['event']['camera']} alle {time.strftime('%d/%m %H:%M', time.localtime(h['event']['start_ms'] / 1000))}" for h in hits)
