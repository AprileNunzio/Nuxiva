import asyncio
import json
import re

from agenti.serverops.ssh import HostKeyError, TransportError
from agenti.serverops.winrm_channel import pinned_fingerprint, pinned_session, scan

METHODS = {"GET": "read", "HEAD": "read", "POST": "write", "PUT": "write", "PATCH": "write", "DELETE": "destructive"}
PATH = re.compile(r"^/[!-~]{0,2047}$")
OUT_LIMIT = 64 * 1024
MAX_BODY = 256 * 1024


def split(command: str) -> tuple[str, str]:
    method, _, path = str(command).partition(" ")
    if method not in METHODS or not PATH.fullmatch(path):
        raise ValueError("remote.invalid.command")
    return method, path


def _call(host: str, port: int, method: str, path: str, kind: str, user: str, secret: bytes, body: str, timeout: int, fingerprint: str) -> dict:
    session = pinned_session(fingerprint)
    headers = {"Accept": "application/json, text/plain;q=0.8", "User-Agent": "nuxiva-serverops"}
    auth = None
    if kind == "token":
        headers["Authorization"] = "Bearer " + secret.decode("utf-8")
    elif kind == "password":
        auth = (user, secret.decode("utf-8"))
    else:
        raise TransportError("remote.invalid.kind")
    data = body.encode("utf-8") if body else None
    if data:
        headers["Content-Type"] = "application/json"
    response = session.request(method, f"https://{host}:{port}{path}", headers=headers, auth=auth, data=data, timeout=timeout, allow_redirects=False)
    text = response.text[-OUT_LIMIT:]
    return {"exit_code": 0 if response.status_code < 400 else response.status_code, "stdout": text, "stderr": "", "http_status": response.status_code}


async def call(host: str, port: int, command: str, kind: str, user: str, secret: bytes, body: str, timeout: int) -> dict:
    method, path = split(command)
    if len(body) > MAX_BODY:
        raise ValueError("remote.invalid.command")
    if body:
        json.loads(body)
    fingerprint = pinned_fingerprint(host, port)
    observed = await scan(host, port)
    if observed != fingerprint:
        raise HostKeyError("remote.host_key_mismatch", observed)
    try:
        return await asyncio.wait_for(asyncio.to_thread(_call, host, port, method, path, kind, user, secret, body, timeout, fingerprint), timeout + 10)
    except asyncio.TimeoutError as exc:
        raise TransportError("remote.timeout") from exc
    except TransportError:
        raise
    except Exception as exc:
        raise TransportError("remote.connect_failed") from exc
