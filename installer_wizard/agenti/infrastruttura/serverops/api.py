from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field

from access import require_admin
from agenti.serverops import service
from agenti.serverops.keystore import Unavailable

public_routes = APIRouter()
admin_routes = APIRouter()


class CredentialIn(BaseModel):
    id: str = Field(min_length=1, max_length=63)
    kind: str = Field(max_length=16)
    host: str = Field(min_length=1, max_length=253)
    user: str = Field(min_length=1, max_length=64)
    secret: str = Field(min_length=1, max_length=16384, repr=False)
    ttl_minutes: int = Field(default=60, ge=1, le=43200)
    max_uses: int = Field(default=service.DEFAULT_USES, ge=1, le=10000)


class PinIn(BaseModel):
    host: str = Field(min_length=1, max_length=253)
    port: int = Field(default=22, ge=1, le=65535)
    fingerprint: str = Field(min_length=10, max_length=128)
    replace: bool = False


def _guard(action):
    try:
        return action()
    except Unavailable as exc:
        raise HTTPException(503, str(exc)) from exc
    except ValueError as exc:
        raise HTTPException(400, str(exc)) from exc


@admin_routes.get("/api/serverops/credentials")
def list_credentials(_: str = Depends(require_admin)):
    return {"items": _guard(service.credentials)}


@admin_routes.post("/api/serverops/credentials")
def store_credential(body: CredentialIn, _: str = Depends(require_admin)):
    _guard(lambda: service.store_credential(body.id, body.kind, body.host, body.user, body.secret, body.ttl_minutes * 60_000, body.max_uses))
    return {"ok": True}


@admin_routes.delete("/api/serverops/credentials/{cred_id}")
def revoke_credential(cred_id: str, erase: bool = False, _: str = Depends(require_admin)):
    _guard(lambda: service.erase(cred_id) if erase else service.revoke(cred_id))
    return {"ok": True}


@admin_routes.post("/api/serverops/credentials/revoke-all")
def revoke_all(_: str = Depends(require_admin)):
    return {"revoked": _guard(service.revoke_all)}


@admin_routes.get("/api/serverops/hosts")
def list_hosts(_: str = Depends(require_admin)):
    return {"items": _guard(service.pinned_hosts)}


@admin_routes.post("/api/serverops/hosts")
def pin_host(body: PinIn, _: str = Depends(require_admin)):
    _guard(lambda: service.pin_host(body.host, body.port, body.fingerprint, body.replace))
    return {"ok": True}


@admin_routes.delete("/api/serverops/hosts/{host}/{port}")
def forget_host(host: str, port: int, _: str = Depends(require_admin)):
    _guard(lambda: service.forget_host(host, port))
    return {"ok": True}
