import http.client
import ssl

from . import tokens
from .keyfile import load_key

SOLAR_PORT = 8081
TIMEOUT_S = 5


def tls_context() -> ssl.SSLContext:
    from enterprise_pki import certs_directory
    context = ssl.create_default_context()
    for name in ("ca.crt", "ca.pem"):
        candidate = certs_directory() / name
        if candidate.exists():
            context.load_verify_locations(cafile=str(candidate))
            break
    context.minimum_version = ssl.TLSVersion.TLSv1_3
    return context


def push(kind: str, uid: str, host: str) -> bool:
    token = tokens.sign(load_key(), kind, uid, uid)
    connection = http.client.HTTPSConnection(host, SOLAR_PORT, timeout=TIMEOUT_S, context=tls_context())
    try:
        connection.request("POST", "/link/command", body=token, headers={"Content-Type": "text/plain"})
        return connection.getresponse().status == 200
    except (OSError, ssl.SSLError, http.client.HTTPException):
        return False
    finally:
        connection.close()


def command(kind: str, host: str, uid: str = "admin") -> tuple[int, bytes]:
    token = tokens.sign(load_key(), kind, uid, uid)
    connection = http.client.HTTPSConnection(host, SOLAR_PORT, timeout=TIMEOUT_S, context=tls_context())
    try:
        connection.request("POST", "/link/command", body=token, headers={"Content-Type": "text/plain"})
        response = connection.getresponse()
        return response.status, response.read(2_000_000)
    except (OSError, ssl.SSLError, http.client.HTTPException):
        return 0, b""
    finally:
        connection.close()
