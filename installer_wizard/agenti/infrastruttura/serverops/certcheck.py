import asyncio
import re
import socket
import ssl
from datetime import datetime, timezone

from cryptography import x509
from cryptography.hazmat.primitives.asymmetric import ec, ed448, ed25519, rsa

from agenti.serverops.dnscheck import DnsError, _name
from agenti.serverops.verify import EXPIRY_WARN_DAYS, TIMEOUT, _check, _summary

WEAK_HASHES = ("md5", "sha1")
MIN_RSA_BITS = 2048
EMAIL = re.compile(r"^[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9.-]{1,190}\.[A-Za-z]{2,24}$")
WEBROOT = re.compile(r"^/[A-Za-z0-9._/-]{1,200}$")


def _handshake(host: str, port: int, strict: bool) -> tuple[bytes, str, str]:
    context = ssl.create_default_context()
    if not strict:
        context.check_hostname = False
        context.verify_mode = ssl.CERT_NONE
    with socket.create_connection((host, port), timeout=TIMEOUT) as raw, context.wrap_socket(raw, server_hostname=host) as tls:
        return tls.getpeercert(binary_form=True), tls.version() or "", tls.cipher()[0] if tls.cipher() else ""


def _matches(host: str, names: list[str]) -> bool:
    for name in names:
        pattern = name.lower()
        if pattern == host:
            return True
        if pattern.startswith("*.") and host.count(".") == pattern.count(".") and host.split(".", 1)[1] == pattern[2:]:
            return True
    return False


def _key(cert: x509.Certificate) -> tuple[str, str]:
    key = cert.public_key()
    if isinstance(key, rsa.RSAPublicKey):
        return ("pass" if key.key_size >= MIN_RSA_BITS else "fail"), f"rsa-{key.key_size}"
    if isinstance(key, ec.EllipticCurvePublicKey):
        return ("pass" if key.curve.key_size >= 256 else "fail"), f"ec-{key.curve.name}"
    if isinstance(key, (ed25519.Ed25519PublicKey, ed448.Ed448PublicKey)):
        return "pass", "eddsa"
    return "warn", type(key).__name__


def _inspect(host: str, port: int) -> list[dict]:
    checks: list[dict] = []
    try:
        der, protocol, _ = _handshake(host, port, False)
    except (OSError, ssl.SSLError) as exc:
        return [_check("cert.reachable", "fail", reason=type(exc).__name__)]
    cert = x509.load_der_x509_certificate(der)
    try:
        _handshake(host, port, True)
        checks.append(_check("cert.trusted", "pass"))
    except ssl.SSLCertVerificationError as exc:
        checks.append(_check("cert.trusted", "fail", reason=str(exc.verify_message or exc.reason or "")))
    except (OSError, ssl.SSLError) as exc:
        checks.append(_check("cert.trusted", "not_run", reason=type(exc).__name__))
    try:
        names = cert.extensions.get_extension_for_class(x509.SubjectAlternativeName).value.get_values_for_type(x509.DNSName)
    except x509.ExtensionNotFound:
        names = []
    checks.append(_check("cert.hostname", "pass" if _matches(host.lower(), names) else "fail", names=names[:20]))
    now = datetime.now(timezone.utc)
    days = (cert.not_valid_after_utc - now).days
    started = cert.not_valid_before_utc <= now
    checks.append(_check("cert.expiry", "fail" if days < 0 or not started else "warn" if days <= EXPIRY_WARN_DAYS else "pass", days_left=days))
    status, kind = _key(cert)
    checks.append(_check("cert.key", status, key=kind))
    algorithm = cert.signature_hash_algorithm.name if cert.signature_hash_algorithm else ""
    checks.append(_check("cert.signature", "fail" if algorithm in WEAK_HASHES else "pass", algorithm=algorithm))
    checks.append(_check("cert.self_signed", "warn" if cert.issuer == cert.subject else "pass"))
    checks.append(_check("cert.protocol", "pass" if protocol in ("TLSv1.2", "TLSv1.3") else "fail", protocol=protocol))
    return checks


async def check_certificate(host: str, port: int = 443) -> dict:
    name = _name(host)
    if not 1 <= int(port) <= 65535:
        raise DnsError("remote.invalid.port")
    checks = await asyncio.to_thread(_inspect, name, int(port))
    summary = _summary(f"{name}:{int(port)}", checks)
    summary["host"] = summary.pop("url")
    return summary


def issue_script(domain: str, email: str, webroot: str) -> str:
    name = _name(domain)
    if not EMAIL.fullmatch(str(email or "")) or not WEBROOT.fullmatch(str(webroot or "")) or ".." in webroot:
        raise ValueError("remote.invalid.command")
    return (
        "#!/usr/bin/env bash\n"
        "set -euo pipefail\n"
        "umask 077\n"
        f"DOMAIN='{name}'\n"
        f"EMAIL='{email}'\n"
        f"WEBROOT='{webroot}'\n"
        "if ! command -v certbot >/dev/null 2>&1; then\n"
        "  echo 'certbot-missing' >&2\n"
        "  exit 3\n"
        "fi\n"
        "certbot certonly --webroot --webroot-path \"$WEBROOT\" --domain \"$DOMAIN\" --email \"$EMAIL\" --agree-tos --no-eff-email --non-interactive --keep-until-expiring\n"
        "test -s \"/etc/letsencrypt/live/$DOMAIN/fullchain.pem\"\n"
        "echo \"issued:$DOMAIN\"\n"
    )
