from fastapi import APIRouter, Depends, HTTPException, Request

from access import require_admin

from agenti.cameras.wizard import WizardError, sessions

router = APIRouter()


def guard(call):
    try:
        return call()
    except WizardError as exc:
        raise HTTPException(exc.status, {"code": exc.code})


async def body_of(request: Request) -> dict:
    try:
        data = await request.json()
    except ValueError:
        raise HTTPException(400, {"code": "cam.input.invalid"})
    if not isinstance(data, dict):
        raise HTTPException(400, {"code": "cam.input.invalid"})
    return data


@router.post("/api/cameras/wizard/sessions")
async def start(request: Request, user: str = Depends(require_admin)):
    body = await body_of(request)
    session = guard(lambda: sessions.start(user, body.get("host", ""), body.get("user", ""), body.get("password", ""),
                                           body.get("port", 0), body.get("allow_basic_plain") is True))
    return {"id": session.id}


@router.get("/api/cameras/wizard/sessions/{sid}")
async def status(sid: str, user: str = Depends(require_admin)):
    return guard(lambda: sessions.get(sid, user).public())


@router.post("/api/cameras/wizard/sessions/{sid}/commit")
async def commit(sid: str, request: Request, user: str = Depends(require_admin)):
    body = await body_of(request)
    return guard(lambda: sessions.commit(sid, user, body))


@router.delete("/api/cameras/wizard/sessions/{sid}")
async def cancel(sid: str, user: str = Depends(require_admin)):
    guard(lambda: sessions.cancel(sid, user))
    return {"ok": True}
