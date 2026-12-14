import json
import time

from fastapi import APIRouter, HTTPException, Request, Response

from access import require_admin
from config import STATE_DIR
from agenti.ear.journal import ID, journal
from agenti.people import people
from state import store

routes = APIRouter()
LINK_FILE = STATE_DIR / "ear_link.json"
FIELD_MAX = 2000


def live_status() -> dict:
    try:
        link = json.loads(LINK_FILE.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {"available": False}
    live = link.get("live") if isinstance(link.get("live"), dict) else {}
    fresh = time.time() - float(link.get("at") or 0) < 30
    return {"available": fresh, **{k: live.get(k) for k in ("mode", "active", "reason", "interval", "decode_ms", "load")}}


def household() -> list[dict]:
    return [{"slug": p["slug"], "name": people.display_name(p)} for p in people.all_profiles(light=True)]


def entry_id(value: str) -> str:
    if not ID.match(value):
        raise HTTPException(400, "Identificativo non valido")
    return value


def number(request: Request, key: str, default: float) -> float:
    try:
        return float(request.query_params.get(key, default))
    except ValueError:
        raise HTTPException(400, f"Valore non valido: {key}")


@routes.get("/api/ear/journal")
async def journal_list(request: Request):
    require_admin(request)
    query = request.query_params
    items = journal.entries(limit=int(number(request, "limit", 40)), before=number(request, "before", 0.0),
                            kind=query.get("kind", "")[:10], speaker=query.get("speaker", "")[:41],
                            verdict=query.get("verdict", "")[:10], query=query.get("q", "")[:80])
    return {"items": items, "stats": journal.stats(), "live": live_status(), "people": household()}


@routes.get("/api/ear/journal/{item}/audio")
async def journal_audio(item: str, request: Request):
    require_admin(request)
    wav = journal.audio(entry_id(item))
    if wav is None:
        raise HTTPException(404, "Registrazione non disponibile")
    try:
        from agenti.sentinel import record as sentinel_record
        sentinel_record.record(
            "sentinel.read", sentinel_record.NUXIVA, "sentinel.audio_playback",
            {"entry_id": item}, "household", "ear"
        )
    except Exception:
        pass
    return Response(wav, media_type="audio/wav", headers={"Cache-Control": "no-store", "X-Content-Type-Options": "nosniff"})


@routes.post("/api/ear/journal/{item}/feedback")
async def journal_feedback(item: str, request: Request):
    require_admin(request)
    body = await request.json()
    verdict = str(body.get("verdict") or "")
    speaker = str(body.get("speaker") or "")[:41]
    if speaker and speaker not in {p["slug"] for p in household()}:
        raise HTTPException(400, "Persona sconosciuta")
    saved = journal.feedback(entry_id(item), verdict, str(body.get("correction") or "")[:FIELD_MAX], speaker,
                             str(body.get("note") or "")[:FIELD_MAX])
    if not saved:
        raise HTTPException(404, "Voce del registro non trovata o verdetto non valido")
    return {"ok": True}


@routes.delete("/api/ear/journal/{item}")
async def journal_delete(item: str, request: Request):
    require_admin(request)
    if not journal.delete(entry_id(item)):
        raise HTTPException(404, "Voce del registro non trovata")
    return {"ok": True}


@routes.post("/api/ear/journal/purge")
async def journal_purge(request: Request):
    require_admin(request)
    removed = journal.purge()
    store.event("INFO", f"Registro dell'ascolto svuotato: {removed} voci", "ear")
    return {"ok": True, "removed": removed}


def _read_review_summary(root) -> dict:
    try:
        raw = json.loads((root / "summary.json").read_text(encoding="utf-8"))
        return raw if isinstance(raw, dict) else {}
    except (OSError, ValueError):
        return {}


def _read_recent_reviews(root, limit: int) -> list[dict]:
    try:
        lines = (root / "reviews.jsonl").read_text(encoding="utf-8").splitlines()[-limit:]
    except OSError:
        return []
    rows = []
    for line in reversed(lines):
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            rows.append(item)
    return rows


@routes.get("/api/ear/reviews")
async def ear_reviews(request: Request):
    require_admin(request)
    from agenti.ear import recorder
    limit = max(1, min(30, int(number(request, "limit", 12))))
    return {
        "summary": _read_review_summary(recorder.ROOT),
        "reviews": _read_recent_reviews(recorder.ROOT, limit),
    }


def _valid_speaker_slug(slug: str) -> str:
    from agenti.ear import idiolect
    if not idiolect.valid_slug(slug):
        raise HTTPException(400, "Identificativo persona non valido")
    return slug


@routes.get("/api/ear/idiolect")
async def ear_idiolect_list(request: Request):
    require_admin(request)
    from agenti.ear import idiolect
    return {"profiles": idiolect.idiolect_store.snapshot(), "people": household()}


@routes.post("/api/ear/idiolect/{slug}/entry")
async def ear_idiolect_upsert(slug: str, request: Request):
    require_admin(request)
    from agenti.ear import idiolect
    clean_slug = _valid_speaker_slug(slug)
    body = await request.json()
    action = str(body.get("action") or "add").strip().lower()
    spoken = str(body.get("spoken") or "").strip()[:80]
    if action == "approve":
        if not idiolect.idiolect_store.approve_entry(clean_slug, spoken):
            raise HTTPException(404, "Voce idioletto non trovata")
        return {"ok": True}
    canonical = str(body.get("canonical") or "").strip()[:80]
    if not idiolect.idiolect_store.add_manual(clean_slug, spoken, canonical):
        raise HTTPException(400, "Espressione non valida")
    return {"ok": True}


@routes.delete("/api/ear/idiolect/{slug}/entry")
async def ear_idiolect_delete(slug: str, request: Request):
    require_admin(request)
    from agenti.ear import idiolect
    clean_slug = _valid_speaker_slug(slug)
    spoken = str(request.query_params.get("spoken") or "").strip()[:80]
    if not idiolect.idiolect_store.remove_entry(clean_slug, spoken):
        raise HTTPException(404, "Voce idioletto non trovata")
    return {"ok": True}


from agenti.ear import enterprise_api as _enterprise_api
from agenti.ear import synapse_api as _synapse_api

routes.include_router(_enterprise_api.routes)
routes.include_router(_synapse_api.routes)
