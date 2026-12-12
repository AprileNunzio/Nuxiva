from fastapi import APIRouter, Depends, HTTPException, Request

from access import require_admin

from agenti.cameras import scene

router = APIRouter()


def guard(call):
    try:
        return call()
    except scene.SceneError as exc:
        raise HTTPException(exc.status, {"code": exc.code})


async def body_of(request: Request) -> dict:
    try:
        data = await request.json()
    except ValueError:
        raise HTTPException(400, {"code": "rule.input.invalid"})
    if not isinstance(data, dict):
        raise HTTPException(400, {"code": "rule.input.invalid"})
    return data


@router.get("/api/cameras/scene")
async def read(_: str = Depends(require_admin)):
    data = scene.load()
    return {"mode": data["mode"], "rules": data["rules"], "modes": list(scene.MODES), "kinds": list(scene.KINDS)}


@router.put("/api/cameras/scene/rules")
async def put_rules(request: Request, _: str = Depends(require_admin)):
    body = await body_of(request)
    rules = body.get("rules")
    if not isinstance(rules, list):
        raise HTTPException(400, {"code": "rule.input.invalid"})
    return {"rules": guard(lambda: scene.set_rules(rules))["rules"]}


@router.put("/api/cameras/scene/mode")
async def put_mode(request: Request, _: str = Depends(require_admin)):
    body = await body_of(request)
    return {"mode": guard(lambda: scene.set_mode(str(body.get("mode", ""))))["mode"]}
