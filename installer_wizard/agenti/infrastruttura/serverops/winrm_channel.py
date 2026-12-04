import asyncio
import socket
import ssl

import native_core
import requests
from requests.adapters import HTTPAdapter

from agenti.serverops import service
from agenti.serverops.ssh import HostKeyError, TransportError

OUT_LIMIT = 64 * 1024
CONNECT_TIMEOUT = 15


class PinnedAdapter(HTTPAdapter):
    def __init__(self, fingerprint_hex: str, **kwargs) -> None:
        self._fingerprint = fingerprint_hex
        super().__init__(**kwargs)

    def init_poolmanager(self, connections, maxsize, block=False, **pool_kwargs):
        pool_kwargs["assert_fingerprint"] = self._fingerprint
        pool_kwargs["assert_hostname"] = False
        super().init_poolmanager(connections, maxsize, block=block, **pool_kwargs)

    def cert_verify(self, conn, url, verify, cert):
        conn.cert_reqs = "CERT_NONE"
        conn.ca_certs = None
        conn.ca_cert_dir = None


def pinned_session(fingerprint: str) -> requests.Session:
    session = requests.Session()
    session.verify = False
    session.trust_env = False
    session.mount("https://", PinnedAdapter(fingerprint.removeprefix("sha256:")))
    return session


def _der(host: str, port: int) -> bytes:
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    context.check_hostname = False
    context.verify_mode = ssl.CERT_NONE
    with socket.create_connection((host, port), timeout=CONNECT_TIMEOUT) as raw, context.wrap_socket(raw) as tls:
        return tls.getpeercert(binary_form=True)


async def scan(host: str, port: int = 5986) -> str:
    try:
        der = await asyncio.to_thread(_der, host, port)
    except (OSError, ssl.SSLError) as exc:
        raise TransportError("remote.connect_failed") from exc
    return str(native_core.symbol("remote_tls_fingerprint")(der))


def pinned_fingerprint(host: str, port: int) -> str:
    for row in service.pinned_hosts():
        if row["endpoint"] == f"{host}:{port}":
            found = [f for f in row["fingerprints"] if f.startswith("sha256:")]
            if len(found) == 1:
                return found[0]
    raise HostKeyError("remote.host_key_unknown", "")


def _run(host: str, port: int, user: str, password: str, script: str, timeout: int, fingerprint: str) -> dict:
    import winrm

    session = winrm.Session(
        f"https://{host}:{port}/wsman", auth=(user, password), transport="ntlm", server_cert_validation="ignore",
        operation_timeout_sec=max(5, timeout), read_timeout_sec=max(10, timeout + 10))
    http = session.protocol.transport.build_session()
    http.mount("https://", PinnedAdapter(fingerprint.removeprefix("sha256:")))
    result = session.run_ps(script)
    return {"exit_code": result.status_code, "stdout": result.std_out.decode("utf-8", "replace")[-OUT_LIMIT:], "stderr": result.std_err.decode("utf-8", "replace")[-OUT_LIMIT:]}


async def run_powershell(host: str, port: int, user: str, password: bytes, script: str, timeout: int) -> dict:
    fingerprint = pinned_fingerprint(host, port)
    observed = await scan(host, port)
    if observed != fingerprint:
        raise HostKeyError("remote.host_key_mismatch", observed)
    try:
        return await asyncio.wait_for(asyncio.to_thread(_run, host, port, user, password.decode("utf-8"), script, timeout, fingerprint), timeout + 20)
    except asyncio.TimeoutError as exc:
        raise TransportError("remote.timeout") from exc
    except Exception as exc:
        raise TransportError("remote.auth_failed" if "401" in str(exc) else "remote.connect_failed") from exc
