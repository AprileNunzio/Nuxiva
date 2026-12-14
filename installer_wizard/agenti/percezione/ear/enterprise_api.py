from __future__ import annotations

from fastapi import APIRouter, HTTPException, Request

from access import require_admin

routes = APIRouter()


@routes.get("/api/ear/enrollment/script")
async def ear_enrollment_script(request: Request):
    require_admin(request)
    from agenti.ear import enrollment_script
    from config import read_env

    env = read_env()
    lang = request.query_params.get("lang") or env.get("NUXIVA_UI_LANG") or "it"
    assistant = str(env.get("NUXIVA_ASSISTANT_NAME") or "Nuxiva")
    return {
        "lang": enrollment_script.resolve_lang(lang),
        "assistant": assistant,
        "steps": enrollment_script.build_guided_plan(lang, assistant),
    }


@routes.post("/api/ear/enrollment/verify")
async def ear_enrollment_verify(request: Request):
    require_admin(request)
    from agenti.ear import enrollment_script, idiolect

    body = await request.json()
    slug = str(body.get("slug") or "").strip()
    if not idiolect.valid_slug(slug):
        raise HTTPException(400, "Identificativo persona non valido")
    expected = str(body.get("expected") or "").strip()[:160]
    heard = str(body.get("heard") or "").strip()[:160]
    lang = enrollment_script.resolve_lang(body.get("lang"))
    duration_s = max(0.3, min(30.0, float(body.get("duration_s") or 1.5)))
    verdict = enrollment_script.apply_certified_step(slug, expected, heard, duration_s, lang)
    return {"ok": verdict["passed"], "verdict": verdict}


@routes.get("/api/ear/telemetry")
async def ear_telemetry(request: Request):
    require_admin(request)
    from agenti.ear import enterprise

    return enterprise.telemetry.snapshot()


@routes.post("/api/ear/idiolect/sync")
async def ear_idiolect_sync(request: Request):
    require_admin(request)
    from agenti.ear import enterprise

    body = await request.json()
    incoming = body.get("rows") if isinstance(body, dict) else []
    if not isinstance(incoming, list):
        raise HTTPException(400, "Payload CRDT non valido")
    merged = enterprise.merge_idiolect_crdt(incoming)
    return {"ok": True, "rows": merged, "count": len(merged)}


@routes.post("/api/ear/gdpr/erase/{slug}")
async def ear_gdpr_erase(slug: str, request: Request):
    require_admin(request)
    from agenti.ear import enterprise, idiolect

    if not idiolect.valid_slug(slug):
        raise HTTPException(400, "Identificativo persona non valido")
    receipt = enterprise.gdpr_erase_person(slug)
    return {"ok": True, **receipt}
