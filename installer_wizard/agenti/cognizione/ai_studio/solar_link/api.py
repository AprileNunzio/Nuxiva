import json
import re

from fastapi import APIRouter, Depends, HTTPException, Request

from access import require_admin

from . import client, program, registry, tokens, updates
from .keyfile import load_key

SOLAR_PORT = client.SOLAR_PORT
HOST_RE = re.compile(r"^[A-Za-z0-9.\-]{1,253}$|^\[[0-9a-fA-F:.]{2,45}\]$")
STATUS_CAPABILITY = {"x-nuxiva-capabilities": ["system.status.read"]}

routes = APIRouter(prefix="/solar", tags=["solar"])


def known_user(uid: str) -> bool:
    from agenti.authz.access_control import bindings
    if uid in bindings():
        return True
    try:
        import pwd
        pwd.getpwnam(uid)
        return True
    except (ImportError, KeyError):
        return False


def _host(request: Request) -> str:
    host = (request.url.hostname or "").strip()
    if not HOST_RE.fullmatch(host):
        raise HTTPException(400, "host_non_valido")
    return host


def _sync(host: str) -> None:
    for uid, kind in registry.pending():
        if client.push(kind, uid, host):
            registry.synced(uid)


def _user(request: Request) -> str:
    from access import session_user
    user = session_user(request)
    if not user:
        raise HTTPException(401, "Accesso richiesto")
    return user


@routes.get("/status", openapi_extra=STATUS_CAPABILITY)
async def status(request: Request):
    user = _user(request)
    _sync(_host(request))
    return {"user": user, "granted": registry.is_granted(user), "port": SOLAR_PORT}


@routes.post("/enter", openapi_extra=STATUS_CAPABILITY)
async def enter(request: Request):
    user = _user(request)
    if request.headers.get("X-Nuxiva-Request") != "1":
        raise HTTPException(403, "Richiesta non valida")
    if not tokens.valid_uid(user) or not registry.is_granted(user):
        raise HTTPException(403, "solar_account_missing")
    host = _host(request)
    return {"url": f"https://{host}:{SOLAR_PORT}/enter", "token": tokens.sign(load_key(), "enter", user, user)}


@routes.get("/accounts")
async def accounts(request: Request, _: str = Depends(require_admin)):
    _sync(_host(request))
    return {"accounts": registry.listing()}


@routes.put("/accounts/{uid}")
async def grant(uid: str, request: Request, _: str = Depends(require_admin)):
    if not tokens.valid_uid(uid) or not known_user(uid):
        raise HTTPException(404, "utente_sconosciuto")
    registry.mark(uid, True, "grant")
    if client.push("grant", uid, _host(request)):
        registry.synced(uid)
    return {"uid": uid, "active": True, "synced": not any(u == uid for u, _k in registry.pending())}


@routes.delete("/accounts/{uid}")
async def revoke(uid: str, request: Request, _: str = Depends(require_admin)):
    if not tokens.valid_uid(uid):
        raise HTTPException(404, "utente_sconosciuto")
    registry.mark(uid, False, "revoke")
    if client.push("revoke", uid, _host(request)):
        registry.synced(uid)
    return {"uid": uid, "active": False, "synced": not any(u == uid for u, _k in registry.pending())}


@routes.get("/program", openapi_extra=STATUS_CAPABILITY)
async def solar_program(request: Request):
    _user(request)
    return program.describe(_host(request), client.tls_context())


@routes.get("/audit")
async def audit(request: Request, _: str = Depends(require_admin)):
    return _relay("audit", request)


@routes.get("/metrics")
async def metrics(request: Request, _: str = Depends(require_admin)):
    return _relay("metrics", request)


def _relay(kind: str, request: Request, uid: str = "admin"):
    status_code, body = client.command(kind, _host(request), uid)
    if status_code != 200:
        raise HTTPException(502, "solar_unreachable")
    try:
        return json.loads(body)
    except ValueError:
        raise HTTPException(502, "solar_risposta_non_valida")


BACKUP_RE = re.compile(r"b[0-9-]{1,23}")


def _backup_name(name: str) -> str:
    if not BACKUP_RE.fullmatch(name):
        raise HTTPException(400, "backup_non_valido")
    return name


def _confirmed(request: Request) -> None:
    if request.headers.get("X-Nuxiva-Request") != "1":
        raise HTTPException(403, "Richiesta non valida")


@routes.post("/backups")
async def backup_create(request: Request, _: str = Depends(require_admin)):
    _confirmed(request)
    return _relay("backup", request)


@routes.post("/backups/{name}/verify")
async def backup_verify(name: str, request: Request, _: str = Depends(require_admin)):
    _confirmed(request)
    return _relay("verify", request, _backup_name(name))


@routes.post("/backups/{name}/restore")
async def backup_restore(name: str, request: Request, _: str = Depends(require_admin)):
    _confirmed(request)
    return _relay("restore", request, _backup_name(name))


@routes.get("/update")
async def update_status(_: str = Depends(require_admin)):
    return updates.status()


@routes.post("/update")
async def update_submit(request: Request, _: str = Depends(require_admin)):
    _confirmed(request)
    declared = request.headers.get("content-length", "")
    if not declared.isdigit() or int(declared) > updates.MAX_BYTES:
        raise HTTPException(413, "pacchetto_troppo_grande")
    data = await request.body()
    try:
        return {"queued": updates.submit(data)}
    except ValueError as error:
        raise HTTPException(400, str(error))
