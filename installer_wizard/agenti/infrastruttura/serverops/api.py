from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field

from access import require_admin
from agenti.serverops import backup, certcheck, dnscheck, executor, learn, runbook, scriptforge, service, ssh, verify, winrm_channel
from agenti.serverops.keystore import Unavailable, audit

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


class ExecIn(BaseModel):
    credential: str = Field(min_length=1, max_length=63)
    host: str = Field(min_length=1, max_length=253)
    user: str = Field(min_length=1, max_length=64)
    command: str = Field(min_length=1, max_length=65536)
    port: int = Field(default=22, ge=1, le=65535)
    timeout: int = Field(default=executor.DEFAULT_TIMEOUT, ge=1, le=executor.MAX_TIMEOUT)
    dry_run: bool = False
    channel: str = Field(default="ssh", max_length=8)


class TransferIn(BaseModel):
    credential: str = Field(min_length=1, max_length=63)
    host: str = Field(min_length=1, max_length=253)
    user: str = Field(min_length=1, max_length=64)
    action: str = Field(max_length=8)
    first: str = Field(min_length=1, max_length=4096)
    second: str = Field(default="", max_length=4096)
    port: int = Field(default=22, ge=1, le=65535)


async def _guard_async(action):
    try:
        return await action()
    except Unavailable as exc:
        raise HTTPException(503, str(exc)) from exc
    except ssh.TransportError as exc:
        raise HTTPException(502, str(exc)) from exc
    except ValueError as exc:
        raise HTTPException(400, str(exc)) from exc


@admin_routes.post("/api/serverops/exec")
async def run_command(body: ExecIn, _: str = Depends(require_admin)):
    return await _guard_async(lambda: executor.execute(body.credential, body.host, body.user, body.command, body.port, body.timeout, body.dry_run, body.channel))


@admin_routes.get("/api/serverops/pending")
def pending(_: str = Depends(require_admin)):
    return {"items": executor.pending(), "mode": executor.mode()}


@admin_routes.post("/api/serverops/confirm/{token}")
async def confirm(token: str, _: str = Depends(require_admin)):
    return await _guard_async(lambda: executor.confirm(token))


@admin_routes.post("/api/serverops/transfer")
async def transfer(body: TransferIn, _: str = Depends(require_admin)):
    return await _guard_async(lambda: executor.transfer(body.credential, body.host, body.user, body.action, body.first, body.second, body.port))


@admin_routes.get("/api/serverops/scan")
async def scan(host: str, port: int = 22, channel: str = "ssh", _: str = Depends(require_admin)):
    scanner = winrm_channel.scan if channel == "winrm" else ssh.scan
    return {"fingerprint": await _guard_async(lambda: scanner(host, port))}


@admin_routes.get("/api/serverops/audit")
def audit_log(limit: int = 100, _: str = Depends(require_admin)):
    return {"items": _guard(lambda: audit.entries(limit))}


class ForgeIn(BaseModel):
    project: str = Field(min_length=1, max_length=40)
    kind: str = Field(max_length=12)
    filename: str = Field(min_length=1, max_length=64)
    content: str = Field(min_length=1, max_length=512 * 1024)
    trial_run: bool = False


@admin_routes.post("/api/serverops/forge")
async def forge(body: ForgeIn, _: str = Depends(require_admin)):
    return await _guard_async(lambda: scriptforge.forge(body.project, body.kind, body.filename, body.content, body.trial_run))


class VerifyIn(BaseModel):
    url: str = Field(min_length=8, max_length=2048)
    strict_tls: bool = True


class StudyIn(BaseModel):
    topic: str = Field(min_length=4, max_length=400)
    profile: str = Field(default="server_linux", max_length=24)
    force: bool = False


@admin_routes.post("/api/serverops/verify")
async def verify_site(body: VerifyIn, _: str = Depends(require_admin)):
    try:
        return await verify.verify_site(body.url, body.strict_tls)
    except verify.VerifyError as exc:
        raise HTTPException(400, str(exc)) from exc


@admin_routes.post("/api/serverops/study")
async def study(body: StudyIn, _: str = Depends(require_admin)):
    return await _guard_async(lambda: learn.study(body.topic, body.profile, force=body.force))


@admin_routes.get("/api/serverops/playbooks")
def playbooks(_: str = Depends(require_admin)):
    return {"items": learn.playbooks()}


class RunbookIn(BaseModel):
    name: str = Field(min_length=1, max_length=60)
    steps: list[dict] = Field(min_length=1, max_length=runbook.MAX_STEPS)
    dry_run: bool = False


@admin_routes.post("/api/serverops/runbooks")
async def start_runbook(body: RunbookIn, _: str = Depends(require_admin)):
    return await _guard_async(lambda: runbook.start(body.name, body.steps, body.dry_run))


@admin_routes.get("/api/serverops/runbooks")
def list_runbooks(_: str = Depends(require_admin)):
    return {"items": runbook.runs()}


@admin_routes.get("/api/serverops/runbooks/{run_id}")
def get_runbook(run_id: str, _: str = Depends(require_admin)):
    return _guard(lambda: runbook.get(run_id))


@admin_routes.post("/api/serverops/runbooks/{run_id}/resume")
async def resume_runbook(run_id: str, _: str = Depends(require_admin)):
    return await _guard_async(lambda: runbook.resume(run_id))


@admin_routes.post("/api/serverops/runbooks/{run_id}/retry")
async def retry_runbook(run_id: str, _: str = Depends(require_admin)):
    return await _guard_async(lambda: runbook.retry(run_id))


class DnsIn(BaseModel):
    domain: str = Field(min_length=3, max_length=253)
    expect: dict[str, list[str]] = Field(default_factory=dict)
    resolvers: list[str] = Field(default_factory=list, max_length=dnscheck.MAX_RESOLVERS)


class CertIn(BaseModel):
    host: str = Field(min_length=3, max_length=253)
    port: int = Field(default=443, ge=1, le=65535)


@admin_routes.post("/api/serverops/dns")
async def check_dns(body: DnsIn, _: str = Depends(require_admin)):
    return await _guard_async(lambda: dnscheck.check_dns(body.domain, body.expect, body.resolvers or None))


@admin_routes.post("/api/serverops/cert")
async def check_cert(body: CertIn, _: str = Depends(require_admin)):
    return await _guard_async(lambda: certcheck.check_certificate(body.host, body.port))


class BackupIn(BaseModel):
    credential: str = Field(min_length=1, max_length=63)
    host: str = Field(min_length=1, max_length=253)
    user: str = Field(min_length=1, max_length=64)
    paths: list[str] = Field(min_length=1, max_length=backup.MAX_PATHS)
    dest: str = Field(default="/var/backups/nuxiva", max_length=200)
    keep: int = Field(default=0, ge=0, le=backup.MAX_KEEP)
    port: int = Field(default=22, ge=1, le=65535)
    dry_run: bool = False


@admin_routes.post("/api/serverops/backup")
async def run_backup(body: BackupIn, _: str = Depends(require_admin)):
    return await _guard_async(lambda: backup.run(body.credential, body.host, body.user, body.paths, body.dest, body.keep, body.port, body.dry_run))
