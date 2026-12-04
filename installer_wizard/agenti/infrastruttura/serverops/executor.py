import asyncio
import hashlib
import json
import secrets
import threading
import time

import native_core
from config import env_get

from agenti.serverops import rest, service, ssh, winrm_channel
from agenti.serverops.keystore import Unavailable, audit, keystore

CONFIRM_TTL_S = 120
MAX_PENDING = 32
DEFAULT_TIMEOUT = 120
MAX_TIMEOUT = 1800
_pending: dict[str, dict] = {}
_lock = threading.Lock()


def mode() -> str:
    value = env_get("NUXIVA_SERVEROPS_MODE", "permissive").strip().lower()
    return value if value in ("permissive", "ask", "strict") else "permissive"


def native(name: str):
    found = native_core.symbol(name)
    if found is None:
        raise Unavailable("remote.native_missing")
    return found


ORDER = ("read", "write", "destructive")


def _effect(args: dict) -> str:
    floor = args.get("min_effect", "read")
    if args.get("upload"):
        return floor
    if args["channel"] == "api":
        return max(rest.METHODS[rest.split(args["command"])[0]], floor, key=ORDER.index)
    return max(str(native("remote_classify")(args["command"])), floor, key=ORDER.index)


def _digest(args: dict) -> str:
    return hashlib.sha256(json.dumps(args, sort_keys=True).encode("utf-8")).hexdigest()


def _issue(args: dict) -> str:
    token = secrets.token_urlsafe(24)
    with _lock:
        now = time.time()
        for key in [k for k, v in _pending.items() if v["expires"] < now]:
            del _pending[key]
        if len(_pending) >= MAX_PENDING:
            raise ValueError("remote.full")
        _pending[token] = {"digest": _digest(args), "expires": now + CONFIRM_TTL_S, "args": args}
    return token


def pending() -> list[dict]:
    now = time.time()
    with _lock:
        return [{"token": t, "host": v["args"]["host"], "command": v["args"]["command"], "expires_in": int(v["expires"] - now)} for t, v in _pending.items() if v["expires"] >= now]


def _take(token: str) -> dict:
    with _lock:
        entry = _pending.pop(token, None)
    if entry is None or entry["expires"] < time.time():
        raise ValueError("remote.confirm_unknown")
    return entry["args"]


def _plan(args: dict, effect: str, decision: str) -> dict:
    return {"effect": effect, "decision": decision, "host": args["host"], "port": args["port"], "user": args["user"], "command": audit_text(args["command"]), "upload": args.get("upload", {}).get("remote", "")}


def audit_text(text: str, secrets: list[bytes] | None = None) -> str:
    return keystore.redact(text, secrets)


async def execute(credential: str, host: str, user: str, command: str, port: int = 22, timeout: int = DEFAULT_TIMEOUT, dry_run: bool = False, channel: str = "ssh", min_effect: str = "read", upload: dict | None = None, body: str = "") -> dict:
    if channel not in ("ssh", "winrm", "api") or (upload and channel != "ssh"):
        raise ValueError("remote.invalid.channel")
    if channel == "api":
        rest.split(command)
    if min_effect not in ORDER:
        raise ValueError("remote.invalid.effect")
    args = {"channel": channel, "credential": credential, "host": host, "user": user, "command": command, "port": int(port), "timeout": max(1, min(MAX_TIMEOUT, int(timeout))), "min_effect": min_effect, "upload": upload or {}, "body": body}
    effect = _effect(args)
    decision = str(native("remote_decide")(mode(), effect))
    plan = _plan(args, effect, decision)
    if dry_run:
        audit.record(host, user, args["channel"], effect, "dry_run", plan["command"], dry_run=True)
        return {"status": "dry_run", "plan": plan}
    if decision == "need_confirm":
        token = _issue(args)
        audit.record(host, user, args["channel"], effect, "pending", plan["command"])
        return {"status": "need_confirm", "token": token, "plan": plan}
    return await _run(args, effect)


async def confirm(token: str) -> dict:
    args = _take(token)
    return await _run(args, _effect(args))


async def _run(args: dict, effect: str) -> dict:
    host, user, command = args["host"], args["user"], args["command"]
    lease = None
    try:
        kind = next((c["kind"] for c in service.credentials() if c["id"] == args["credential"]), "")
        secret = service.lease(args["credential"], host, user)
        lease = secret
        if args["channel"] == "winrm":
            outcome = await winrm_channel.run_powershell(host, args["port"], user, secret, command, args["timeout"])
            return _finish(args, effect, outcome, secret)
        if args["channel"] == "api":
            outcome = await rest.call(host, args["port"], command, kind, user, secret, args["body"], args["timeout"])
            return _finish(args, effect, outcome, secret)
        conn = await ssh.open_connection(host, args["port"], user, kind, secret)
    except (ValueError, ssh.TransportError, ssh.HostKeyError) as exc:
        code = getattr(exc, "code", None) or str(exc)
        audit.record(host, user, args["channel"], effect, "denied", f"{command} -> {code}", secrets=[lease] if lease else None)
        return {"status": "error", "code": code, **({"fingerprint": exc.fingerprint} if isinstance(exc, ssh.HostKeyError) else {})}
    try:
        if args.get("upload"):
            await ssh.put(conn, args["upload"]["local"], args["upload"]["remote"])
        outcome = await ssh.run(conn, command, args["timeout"])
    except ssh.TransportError as exc:
        audit.record(host, user, args["channel"], effect, "failed", f"{command} -> {exc}", secrets=[secret])
        return {"status": "error", "code": str(exc)}
    finally:
        conn.close()
        await conn.wait_closed()
    return _finish(args, effect, outcome, secret)


def _finish(args: dict, effect: str, outcome: dict, secret: bytes) -> dict:
    clean = {k: audit_text(v, [secret]) if isinstance(v, str) else v for k, v in outcome.items()}
    status = "ok" if outcome["exit_code"] == 0 else "failed"
    audit.record(args["host"], args["user"], args["channel"], effect, status, f"{args['command']} -> {clean['stdout'][:120]}", exit_code=outcome["exit_code"], secrets=[secret])
    return {"status": status, **clean}


async def transfer(credential: str, host: str, user: str, action: str, first: str, second: str = "", port: int = 22) -> dict:
    effect = "read" if action in ("get", "list") else "write"
    kind = next((c["kind"] for c in service.credentials() if c["id"] == credential), "")
    try:
        secret = service.lease(credential, host, user)
        conn = await ssh.open_connection(host, int(port), user, kind, secret)
    except (ValueError, ssh.TransportError, ssh.HostKeyError) as exc:
        code = getattr(exc, "code", None) or str(exc)
        audit.record(host, user, "sftp", effect, "denied", f"{action} {first} -> {code}")
        return {"status": "error", "code": code, **({"fingerprint": exc.fingerprint} if isinstance(exc, ssh.HostKeyError) else {})}
    try:
        if action == "put":
            result = await ssh.put(conn, first, second)
        elif action == "get":
            result = await ssh.get(conn, first, second)
        elif action == "list":
            result = await ssh.listdir(conn, first)
        else:
            raise ssh.TransportError("remote.invalid.action")
    except ssh.TransportError as exc:
        audit.record(host, user, "sftp", effect, "failed", f"{action} {first} -> {exc}", secrets=[secret])
        return {"status": "error", "code": str(exc)}
    except (OSError, asyncio.TimeoutError) as exc:
        audit.record(host, user, "sftp", effect, "failed", f"{action} {first} -> {type(exc).__name__}", secrets=[secret])
        return {"status": "error", "code": "remote.transfer_failed"}
    finally:
        conn.close()
        await conn.wait_closed()
    audit.record(host, user, "sftp", effect, "ok", f"{action} {first} {second}", secrets=[secret])
    return {"status": "ok", **result}


__all__ = ["execute", "confirm", "transfer", "pending", "mode"]
