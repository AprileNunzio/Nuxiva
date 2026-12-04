import asyncio
from pathlib import Path

import asyncssh
from config import STATE_DIR

from agenti.serverops import service

WORK = Path(STATE_DIR) / "serverops" / "work"
OUT_LIMIT = 64 * 1024
CONNECT_TIMEOUT = 15
SFTP_MAX_BYTES = 512 * 1024 * 1024
MAX_LIST = 500


class HostKeyError(Exception):
    def __init__(self, code: str, fingerprint: str) -> None:
        super().__init__(code)
        self.code = code
        self.fingerprint = fingerprint


class TransportError(Exception):
    pass


class _Pinned(asyncssh.SSHClient):
    def __init__(self, host: str, port: int) -> None:
        self.host = host
        self.port = port
        self.observed = ""
        self.verdict = "unknown"

    def validate_host_public_key(self, host, addr, port, key) -> bool:
        self.observed = key.get_fingerprint("sha256")
        self.verdict = service.verify_host(self.host, self.port, self.observed)
        return self.verdict == "trusted"


def _failure(client: _Pinned, exc: Exception) -> Exception:
    if isinstance(exc, asyncssh.HostKeyNotVerifiable) and client.observed:
        code = "remote.host_key_mismatch" if client.verdict == "mismatch" else "remote.host_key_unknown"
        return HostKeyError(code, client.observed)
    if isinstance(exc, asyncssh.PermissionDenied):
        return TransportError("remote.auth_failed")
    if isinstance(exc, (asyncio.TimeoutError, TimeoutError)):
        return TransportError("remote.timeout")
    return TransportError("remote.connect_failed")


async def _connect(host: str, port: int, **options):
    holder: list[_Pinned] = []

    def factory() -> _Pinned:
        client = _Pinned(host, port)
        holder.append(client)
        return client

    try:
        conn, _ = await asyncio.wait_for(
            asyncssh.create_connection(
                factory, host, port, known_hosts=(), client_keys=None, agent_path=None, config=None,
                login_timeout=CONNECT_TIMEOUT, **options),
            CONNECT_TIMEOUT + 5)
        return conn
    except (asyncssh.Error, OSError, asyncio.TimeoutError) as exc:
        raise _failure(holder[0], exc) if holder else TransportError("remote.connect_failed") from exc


async def scan(host: str, port: int = 22) -> str:
    try:
        await _connect(host, port, username="nuxiva-scan", password=None, preferred_auth="none")
    except HostKeyError as exc:
        return exc.fingerprint
    except TransportError as exc:
        raise exc
    raise TransportError("remote.scan_failed")


async def open_connection(host: str, port: int, user: str, kind: str, secret: bytes):
    if kind == "password":
        return await _connect(host, port, username=user, password=secret.decode("utf-8"), preferred_auth="password,keyboard-interactive")
    if kind == "private_key":
        try:
            key = asyncssh.import_private_key(secret)
        except (asyncssh.KeyImportError, ValueError) as exc:
            raise TransportError("remote.invalid.secret") from exc
        return await _connect(host, port, username=user, client_keys=[key], preferred_auth="publickey")
    raise TransportError("remote.invalid.kind")


def _clip(data) -> str:
    text = data if isinstance(data, str) else bytes(data).decode("utf-8", "replace")
    return text[-OUT_LIMIT:]


async def run(conn, command: str, timeout: int) -> dict:
    try:
        result = await asyncio.wait_for(conn.run(command, check=False), timeout)
    except asyncio.TimeoutError:
        return {"exit_code": 124, "stdout": "", "stderr": "remote.timeout"}
    return {"exit_code": result.exit_status if result.exit_status is not None else -1, "stdout": _clip(result.stdout or ""), "stderr": _clip(result.stderr or "")}


def _local(path: str) -> Path:
    WORK.mkdir(parents=True, exist_ok=True)
    base = WORK.resolve()
    target = (base / path.lstrip("/\\")).resolve()
    if not target.is_relative_to(base):
        raise TransportError("remote.path_denied")
    return target


def _remote(path: str) -> str:
    if not path or "\0" in path or len(path) > 4096:
        raise TransportError("remote.path_denied")
    return path


async def put(conn, local: str, remote: str) -> dict:
    source = _local(local)
    if not source.is_file() or source.stat().st_size > SFTP_MAX_BYTES:
        raise TransportError("remote.path_denied")
    async with conn.start_sftp_client() as sftp:
        await sftp.put(str(source), _remote(remote))
    return {"bytes": source.stat().st_size}


async def get(conn, remote: str, local: str) -> dict:
    target = _local(local)
    target.parent.mkdir(parents=True, exist_ok=True)
    async with conn.start_sftp_client() as sftp:
        attrs = await sftp.stat(_remote(remote))
        if (attrs.size or 0) > SFTP_MAX_BYTES:
            raise TransportError("remote.path_denied")
        await sftp.get(remote, str(target))
    return {"bytes": target.stat().st_size}


async def listdir(conn, remote: str) -> dict:
    async with conn.start_sftp_client() as sftp:
        names = sorted(await sftp.listdir(_remote(remote)))
    return {"entries": names[:MAX_LIST]}
