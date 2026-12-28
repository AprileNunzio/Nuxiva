import asyncio
import logging
import os
import re
import secrets
import sqlite3
import time
from pathlib import Path

from fastapi import APIRouter, Depends, HTTPException, Request, Response

from access import require_admin, require_display
from config import STATE_DIR
from core_client import core
from agenti.chat import voice_id
from agenti.games import saves as games_saves
from agenti.people import connectors, faces, insight_api, onboarding_api, overview, panel, people, views, voice_training
from agenti.people.mentions import mentions
from agenti.people.fingerprint import api as fingerprint_api
from agenti.people.fingerprint.store import bindings as fingerprint_bindings
from agenti.medico.wellbeing import api as wellbeing_api
from agenti.medico.wellbeing import service as wellbeing_service
from agenti.medico.vitals import api as vitals_api
from agenti.medico.vitals.book import book as vitals_book
from agenti.medico.vitals.journal import journal as vitals_journal
from agenti.medico.vitals.live import live as vitals_live
from agenti.medico.vitals.history import history as vitals_history
from agenti.vision.proxy import vision_proxy
from agenti.voices.catalog import VOICES
from state import store
from tasks import background

log = logging.getLogger("nuxiva.people")
admin_routes = APIRouter()
public_routes = APIRouter()
TRAINING_BODY_LIMIT = 65536
FACES = Path(os.environ.get("NUXIVA_FACES_DIR", str(STATE_DIR / "faces")))


def is_scanned_unnamed(p: dict) -> bool:
    name = (p.get("name") or "").strip()
    slug = (p.get("slug") or "").strip()
    
    is_generic_name = bool(re.match(r"^(ospite|sconosciuto|guest|unknown)(\s+\d+)?$", name, re.I))
    
    if name and not is_generic_name:
        return False

    if slug.startswith("ospite-") or slug.startswith("sconosciut") or slug.startswith("guest-"):
        return True
    if is_generic_name:
        return True
    if p.get("auto") and (not p.get("first_name") or name.lower().startswith("ospite")):
        return True
    return False


async def sync_person_neuron(slug: str) -> None:
    p = people.get(slug)
    if not p:
        return
    props = {"role": p.get("role"), "preferences": p.get("preferences", {}),
             "habits": p["habits"]["summary"], "visits": p.get("stats", {}).get("visits", 0)}
    await core.remember(("node", {"id": f"person:{slug}", "node_type": "USER", "label": p["name"], "properties": props}))


@admin_routes.get("/api/people")
async def admin_people_list(_: str = Depends(require_admin)):
    for slug in faces.sync_gallery(FACES) + await faces.sync_vision():
        store.event("INFO", f"Volto rilevato aggiunto a Persone: {slug}", "people")
    plist = people.all_profiles()
    for p in plist:
        p["is_scanned"] = is_scanned_unnamed(p)
        p["quality_pct"] = faces.quality(FACES, p["slug"])
    return {"people": plist, "roles": people.ROLES, "voices": VOICES}


@admin_routes.get("/api/people/schema")
async def admin_people_schema(_: str = Depends(require_admin)):
    return {**people.schema(), "voices": VOICES}


@admin_routes.get("/api/people/reminders")
async def admin_reminders(days: int = 30, _: str = Depends(require_admin)):
    return {"reminders": people.reminders(max(1, min(days, 366)))}


@admin_routes.get("/api/people/{slug}")
async def admin_person(slug: str, _: str = Depends(require_admin)):
    p = people.get(slug)
    if not p:
        raise HTTPException(404, "Persona non trovata")
    p["sessions"] = p.get("sessions", [])[-50:]
    p["voiceprint"] = voice_id.status(slug)
    p["is_scanned"] = is_scanned_unnamed(p)
    p["quality_pct"] = faces.quality(FACES, slug)
    return p


@admin_routes.get("/api/people/{slug}/overview")
async def admin_person_overview(slug: str, _: str = Depends(require_admin)):
    try:
        return await asyncio.to_thread(overview.build, people.slugify(slug), people.SECTIONS, FACES)
    except KeyError:
        raise HTTPException(404, "Persona non trovata") from None


@admin_routes.post("/api/people")
async def admin_person_create(request: Request, user: str = Depends(require_admin)):
    name = str((await request.json()).get("name", "")).strip()
    if not name or len(name) > 40:
        raise HTTPException(400, "Nome non valido")
    p = people.ensure(people.slugify(name), name)
    mentions.invalidate()
    background(sync_person_neuron(p["slug"]))
    store.event("INFO", f"Profilo creato: {name} (da {user})", "people")
    return p


@admin_routes.put("/api/people/{slug}")
async def admin_person_update(slug: str, request: Request, _: str = Depends(require_admin)):
    changes = await request.json()
    try:
        p = people.update(slug, changes)
    except KeyError:
        raise HTTPException(404, "Persona non trovata")
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    vision_synced = True
    if changes.get("name"):
        try:
            await vision_proxy(f"/people/{people.slugify(slug)}", "PATCH", {"name": p["name"]})
        except HTTPException as exc:
            if exc.status_code != 503:
                raise
            vision_synced = False
            log.warning("Nome salvato ma servizio di visione non raggiungibile: %s", people.slugify(slug))
    mentions.invalidate()
    background(sync_person_neuron(slug))
    return {"ok": True, "updated_at": p["updated_at"], "vision_synced": vision_synced}


@admin_routes.post("/api/people/{slug}/voice-training/start")
async def admin_voice_training_start(slug: str, user: str = Depends(require_admin)):
    profile = people.load(slug)
    if not profile:
        raise HTTPException(404, "Persona non trovata")
    store.voice_training = {"id": secrets.token_hex(6), "at": time.time(), **voice_id.session(profile)}
    store.touch()
    store.event("INFO", f"Addestramento vocale di {profile['name']} avviato sul display da {user}", "people")
    return store.voice_training


@admin_routes.delete("/api/people/{slug}/voice-training")
async def admin_voice_training_forget(slug: str, user: str = Depends(require_admin)):
    profile = people.load(slug)
    if not profile:
        raise HTTPException(404, "Persona non trovata")
    profile.pop("voice_training", None)
    people.save(profile)
    store.event("INFO", f"Dizionario vocale cancellato: {slug} (da {user})", "people")
    return {"ok": True}


@public_routes.post("/api/people/{slug}/voice-training")
async def display_voice_training_save(slug: str, request: Request):
    require_display(request)
    if int(request.headers.get("content-length") or 0) > TRAINING_BODY_LIMIT:
        raise HTTPException(413, "Richiesta troppo grande")
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "Richiesta non valida")
    try:
        result = voice_training.record(slug, body.get("lang"), body.get("answers"), setup=body.get("setup") is True)
    except LookupError:
        raise HTTPException(404, "Persona non trovata")
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    voice_training.close_setup(slug)
    if store.voice_training.get("slug") == people.slugify(slug):
        store.voice_training = {}
        store.touch()
    store.event("INFO", f"Addestramento vocale di {slug} completato: {result['score']}% riconosciuto", "people")
    return result


@public_routes.post("/api/people/{slug}/setup-view")
async def display_setup_view(slug: str, request: Request):
    """Face capture requested by the display during a guided user setup started by voice."""
    require_display(request)
    kind = str(request.query_params.get("kind", ""))
    if kind not in voice_training.FACE_VIEWS:
        raise HTTPException(400, "Tipo di vista non valido")
    if not voice_training.setup_open(slug):
        raise HTTPException(403, "Nessuna configurazione utente in corso")
    profile = people.load(slug)
    if not profile:
        raise HTTPException(404, "Persona non trovata")
    resp = await views._forward(f"/people/{people.slugify(slug)}/views/capture", {"kind": kind, "name": profile["name"]},
                                None, 30)
    if resp.status_code == 200:
        store.event("INFO", f"Configurazione utente: vista {kind} acquisita per {profile['name']}", "people")
    return resp


@admin_routes.delete("/api/people/{slug}/voiceprint")
async def admin_person_voiceprint_delete(slug: str, user: str = Depends(require_admin)):
    if not people.load(slug):
        raise HTTPException(404, "Persona non trovata")
    voice_id.forget(slug)
    store.event("INFO", f"Impronta vocale cancellata: {slug} (da {user})", "people")
    return {"ok": True, "voiceprint": voice_id.status(slug)}


@admin_routes.delete("/api/people/{slug}")
async def admin_person_delete(slug: str, user: str = Depends(require_admin)):
    from agenti.sentinel import memory_people
    profile = people.load(slug)
    people.delete(slug)
    try:
        memory_people.forget(slug, profile)
    except (OSError, ValueError) as exc:
        log.error("Ricordi di Sentinella di %s non cancellati: %s", slug, exc)
    mentions.invalidate()
    vitals_book.forget_person(slug)
    vitals_live.forget(slug)
    vitals_history.forget(slug)
    games_saves.forget(slug)
    fingerprint_bindings.forget(slug)
    wellbeing_service.forget(slug)
    vitals_journal.forget(slug)
    from agenti.sports.prefs import prefs as sports_prefs
    try:
        sports_prefs.forget(slug)
    except OSError as exc:
        log.warning("Preferenze sportive di %s non cancellate: %s", slug, exc)
    from agenti.habits.service import habits
    try:
        habits.journal.forget(slug)
    except sqlite3.Error as exc:
        log.warning("Abitudini di %s non cancellate: %s", slug, exc)
    await vision_proxy(f"/people/{slug}", "DELETE")
    store.event("INFO", f"Persona eliminata con tutti i dati: {slug} (da {user})", "people")
    return {"ok": True}


@admin_routes.post("/api/people/{from_slug}/associate")
async def admin_person_associate(from_slug: str, request: Request, user: str = Depends(require_admin)):
    to_slug = str((await request.json()).get("to_slug", "")).strip()
    if not to_slug:
        raise HTTPException(400, "Destinatario mancante")
    from agenti.sentinel import memory_people
    source = memory_people.who_for(from_slug)
    target = await faces.associate(from_slug, to_slug)
    try:
        memory_people.associate(source, people.slugify(to_slug))
    except (OSError, ValueError) as exc:
        log.error("Ricordi di Sentinella di %s non ricollegati: %s", from_slug, exc)
    from agenti.vision.nightly import optimize_person
    opt = optimize_person(people.slugify(to_slug))
    store.event("INFO", f"Volto scansionato {from_slug} associato a {target['name']} da {user}", "people")
    return {"ok": True, "target": target, "optimization": opt}


@admin_routes.get("/api/people/{slug}/photos")
async def admin_person_photos(slug: str, _: str = Depends(require_admin)):
    clean = people.slugify(slug)
    d = FACES / clean
    if not d.is_dir():
        return {"photos": []}
    photos_dir = d / "photos"
    photos_dir.mkdir(parents=True, exist_ok=True)
    items = []
    primary = d / "photo.jpg"
    from agenti.people.photos import primary_twin
    twin = primary_twin(d)
    if primary.is_file() and not twin:
        stat = primary.stat()
        items.append({
            "id": "photo_primary",
            "filename": "photo.jpg",
            "is_primary": True,
            "url": f"/api/vision/people/{clean}/photo.jpg",
            "kind": "front",
            "created_at": stat.st_mtime,
            "quality_pct": faces.quality(FACES, clean),
        })
    for f in sorted(photos_dir.glob("*.jpg"), key=lambda p: -p.stat().st_mtime):
        stat = f.stat()
        items.append({
            "id": f.name,
            "filename": f.name,
            "is_primary": f.name == twin,
            "url": f"/api/people/{clean}/photos/{f.name}",
            "kind": views.kind_of(f.stem),
            "created_at": stat.st_mtime,
            "quality_pct": faces.quality(FACES, clean),
        })
    return {"photos": items}


@admin_routes.get("/api/people/{slug}/photos/{photo_id}")
async def admin_person_photo_file(slug: str, photo_id: str, _: str = Depends(require_admin)):
    clean = people.slugify(slug)
    views.check_photo_id(photo_id)
    p_path = FACES / clean / "photos" / photo_id
    if p_path.is_file():
        return Response(p_path.read_bytes(), media_type="image/jpeg", headers={"Cache-Control": "private, no-store"})
    if photo_id in ("photo.jpg", "photo_primary") and (FACES / clean / "photo.jpg").is_file():
        return Response((FACES / clean / "photo.jpg").read_bytes(), media_type="image/jpeg")
    raise HTTPException(404, "Foto non trovata")


@admin_routes.delete("/api/people/{slug}/photos/{photo_id}")
async def admin_person_photo_delete(slug: str, photo_id: str, user: str = Depends(require_admin)):
    clean = people.slugify(slug)
    views.check_photo_id(photo_id)
    d = FACES / clean
    if not d.is_dir():
        raise HTTPException(404, "Persona non trovata")
    try:
        from agenti.people.photos import delete_photo
        delete_photo(d, photo_id, views.kind_of)
    except FileNotFoundError:
        raise HTTPException(404, "Foto non trovata")
    except OSError as exc:
        raise HTTPException(500, f"Foto non eliminata: {exc}")

    from agenti.vision.nightly import optimize_person
    opt = optimize_person(clean)
    store.event("INFO", f"Foto eliminata da galleria di {clean} da {user}", "vision")
    return {"ok": True, "optimization": opt}


@admin_routes.post("/api/people/{slug}/samples/clear")
async def admin_person_samples_clear(slug: str, user: str = Depends(require_admin)):
    from agenti.people.photos import clear_samples
    clean = people.slugify(slug)
    d = FACES / clean
    if not d.is_dir():
        raise HTTPException(404, "Persona non trovata")
    removed = clear_samples(d)
    store.event("INFO", f"Campioni di riconoscimento azzerati per {clean} da {user}", "vision")
    return {"ok": True, "removed": removed}


@admin_routes.post("/api/people/{slug}/reproject")
async def admin_person_reproject(slug: str, user: str = Depends(require_admin)):
    clean = people.slugify(slug)
    from agenti.vision.nightly import optimize_person
    opt = optimize_person(clean)
    store.event("INFO", f"Riconoscimento riprogettato e ricalibrato per {clean} da {user}", "vision")
    return {"ok": True, "optimization": opt, "quality_pct": opt.get("quality_pct", 75)}


@admin_routes.post("/api/people/optimize-nightly")
async def admin_people_optimize_all(user: str = Depends(require_admin)):
    from agenti.vision.nightly import optimize_all
    res = optimize_all()
    store.event("INFO", f"Ottimizzazione notturna biometrica avviata manualmente da {user}", "vision")
    return res


admin_routes.include_router(views.admin_routes)
admin_routes.include_router(insight_api.admin_routes)
public_routes.include_router(panel.public_routes)
admin_routes.include_router(vitals_api.admin_routes)
public_routes.include_router(vitals_api.public_routes)
admin_routes.include_router(fingerprint_api.admin_routes)
admin_routes.include_router(wellbeing_api.admin_routes)
admin_routes.include_router(onboarding_api.admin_routes)
public_routes.include_router(fingerprint_api.public_routes)


@admin_routes.get("/api/people/{slug}/connectors")
async def person_connectors(slug: str, _: str = Depends(require_admin)):
    if not people.load(slug):
        raise HTTPException(404, "Persona non trovata")
    return {"connectors": connectors.listing(slug)}
