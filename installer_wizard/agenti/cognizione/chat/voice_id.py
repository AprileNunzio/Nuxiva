import json
import re
import time
from pathlib import Path

from config import STATE_DIR, read_env

from agenti.chat import context as request_context
from agenti.people import identity, people, voice_training

PRINTS = Path("/var/lib/nuxiva/voiceprints")
OFFERS = STATE_DIR / "voice_offers.json"
OFFER_EVERY = 3 * 86400
ENROLL = re.compile(
    r"\b(?:impara|registra|memorizza|riconosci|configura|avvia|inizia|attiva)\b.{0,32}"
    r"\b(?:(?:la )?mia voce|timbro(?: di voce)?|riconoscimento (?:della )?voce|riconoscimento vocale)\b"
    r"|\btest (?:di lettura|vocale)\b"
    r"|\b(?:start|begin|launch|open|configure)\b.{0,24}\bvoice (?:recognition|enrollment|profile)\b"
    r"|\b(?:iniciar|activar|configurar)\b.{0,24}\breconocimiento (?:de )?voz\b"
    r"|\b(?:démarrer|lancer|activer|configurer)\b.{0,24}\breconnaissance vocale\b",
    re.I,
)
SETUP = re.compile(r"\b(?:avvia|inizia|fai|rifai|ripeti|ricomincia)\b.{0,12}\bconfigurazione\b.{0,12}\b(?:utente|"
                   r"del (?:mio )?profilo|da zero|personale)\b|\bconfigurami da zero\b|\b(?:start|run) (?:the )?user setup\b",
                   re.I)
SLUG = re.compile(r"^[a-z0-9-]{1,40}$")
FORGET = re.compile(r"\b(?:dimentica|cancella|elimina)\b.{0,15}\b(?:la )?mia voce\b", re.I)


def corrected(slug: str, text: str) -> str:
    """Fixes words the recogniser is known to mishear for this voice (learned while reading during setup)."""
    if not slug or not SLUG.match(slug):
        return text
    try:
        return voice_training.corrected(slug, text)
    except (OSError, ValueError):
        return text


def status(slug: str) -> dict:
    try:
        meta = json.loads((PRINTS / f"{slug}.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {"samples": 0, "enrolled": False}
    return {"samples": int(meta.get("samples", 0)), "enrolled": bool(meta.get("enrolled")), "updated": meta.get("updated")}


def forget(slug: str) -> None:
    for ext in ("npy", "json"):
        (PRINTS / f"{slug}.{ext}").unlink(missing_ok=True)


def _offers() -> dict:
    try:
        return json.loads(OFFERS.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def offer(voice_known: bool | None) -> str:
    if voice_known is not False:
        return ""
    profile = identity.current()
    if not profile or not identity.alone(profile) or status(profile["slug"])["enrolled"]:
        return ""
    offers = _offers()
    if time.time() - offers.get(profile["slug"], 0) < OFFER_EVERY:
        return ""
    offers[profile["slug"]] = time.time()
    OFFERS.write_text(json.dumps(offers), encoding="utf-8")
    name = identity.first_name(profile)
    return (f" A proposito, {name}: la riconosco dal volto ma non ancora dalla voce. "
            "Se desidera, mi dica «impara la mia voce» e facciamo un test di lettura di un minuto. È facoltativo.")


def _setup_person() -> dict | None:
    """Who the setup is for: the recognised voice, else the only known face, else a new profile for a stranger."""
    voice = request_context.voice.get()
    heard = people.load(voice) if voice else None
    if heard:
        return heard
    here = identity.present()
    if len(here) == 1:
        return here[0]
    if not here and identity.strangers() > 0:
        profile = people.ensure(f"utente-{int(time.time())}", "Nuovo utente")
        profile["auto"] = True
        people.save(profile)
        return profile
    return None


def setup(text: str) -> tuple[str, dict] | None:
    if not SETUP.search(text):
        return None
    profile = _setup_person()
    if not profile:
        return ("Si metta da solo davanti alla webcam e ripeta «avvia configurazione utente»: "
                "prima devo vedere chi sto configurando.", {"mode": "face"})
    slug = profile["slug"]
    forget(slug)
    voice_training.open_setup(slug)
    name = identity.first_name(profile) if not profile.get("auto") else ""
    intro = f"Iniziamo da zero, {name}." if name else "Iniziamo da zero."
    return (f"{intro} Prima guardi la webcam come le indico sullo schermo, poi legga ad alta voce le frasi e il testo "
            "che compaiono: così imparo il suo volto, la sua voce e come pronuncia le parole.", session(profile, setup=True))


def command(text: str) -> tuple[str, dict] | None:
    configured = setup(text)
    if configured:
        return configured
    if not (ENROLL.search(text) or FORGET.search(text)):
        return None
    profile = identity.current(request_context.voice.get())
    if not profile or not identity.present():
        return "Si metta davanti alla webcam, signore: prima devo vederla, così so a chi appartiene la voce.", {"mode": "face"}
    name, slug = identity.first_name(profile), profile["slug"]
    if FORGET.search(text):
        forget(slug)
        return f"Fatto, {name}: ho cancellato la sua impronta vocale.", {"mode": "face"}
    return (f"Perfetto, {name}. Ripeta ad alta voce le frasi che compaiono sullo schermo, una alla volta, "
            "anche piano, a voce alta e da lontano, quando glielo indico: imparo la sua voce e come pronuncia il mio nome.", session(profile))


def session(profile: dict, setup: bool = False) -> dict:
    lang = voice_training.language(profile.get("language") or read_env().get("NUXIVA_UI_LANG"))
    steps = voice_training.setup_plan(lang) if setup else voice_training.plan(lang)
    return {
        "mode": "enroll",
        "app": "ear_log",
        "guided": True,
        "train": True,
        "slug": profile["slug"],
        "name": identity.first_name(profile),
        "lang": lang,
        "assistant": voice_training.get_assistant_name(),
        "plan": steps,
        "setup": setup,
    }
