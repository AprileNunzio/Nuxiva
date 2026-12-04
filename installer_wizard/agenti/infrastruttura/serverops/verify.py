import asyncio
import http.client
import re
import socket
import ssl
import time
from datetime import datetime, timezone
from urllib.parse import urlsplit

from cryptography import x509

TIMEOUT = 10
EXPIRY_WARN_DAYS = 14
HOST = re.compile(r"^[A-Za-z0-9]([A-Za-z0-9.:-]{0,251}[A-Za-z0-9])?$")
HEADERS = ("strict-transport-security", "content-security-policy", "x-content-type-options", "referrer-policy", "x-frame-options")
REDIRECTS = (301, 302, 303, 307, 308)


class VerifyError(ValueError):
    pass


def _target(url: str) -> tuple[str, str, int, str]:
    parts = urlsplit(str(url or "").strip())
    if parts.scheme not in ("http", "https") or not parts.hostname or not HOST.fullmatch(parts.hostname):
        raise VerifyError("remote.invalid.host")
    try:
        port = parts.port or (443 if parts.scheme == "https" else 80)
    except ValueError as exc:
        raise VerifyError("remote.invalid.port") from exc
    path = (parts.path or "/") + (f"?{parts.query}" if parts.query else "")
    return parts.scheme, parts.hostname, port, path


def _context(strict: bool) -> ssl.SSLContext:
    context = ssl.create_default_context()
    if not strict:
        context.check_hostname = False
        context.verify_mode = ssl.CERT_NONE
    return context


def _fetch(scheme: str, host: str, port: int, path: str, strict: bool) -> dict:
    started = time.monotonic()
    connection = (http.client.HTTPSConnection(host, port, timeout=TIMEOUT, context=_context(strict)) if scheme == "https"
                  else http.client.HTTPConnection(host, port, timeout=TIMEOUT))
    try:
        connection.request("GET", path, headers={"Host": host if port in (80, 443) else f"{host}:{port}", "User-Agent": "nuxiva-verify", "Connection": "close"})
        response = connection.getresponse()
        response.read(4096)
        headers = {k.lower(): v for k, v in response.getheaders()}
        return {"status": response.status, "headers": headers, "location": headers.get("location", ""), "elapsed_ms": int((time.monotonic() - started) * 1000)}
    finally:
        connection.close()


def _certificate(host: str, port: int) -> dict:
    context = _context(False)
    with socket.create_connection((host, port), timeout=TIMEOUT) as raw, context.wrap_socket(raw, server_hostname=host) as tls:
        der = tls.getpeercert(binary_form=True)
        version = tls.version()
    cert = x509.load_der_x509_certificate(der)
    expires = cert.not_valid_after_utc
    return {"days_left": (expires - datetime.now(timezone.utc)).days, "protocol": version or ""}


def _check(identifier: str, status: str, **evidence) -> dict:
    return {"id": identifier, "status": status, "evidence": evidence}


def _header_checks(scheme: str, headers: dict) -> list[dict]:
    rows = []
    for name in HEADERS:
        value = headers.get(name, "")
        if name == "strict-transport-security":
            rows.append(_check(f"header.{name}", "not_run" if scheme != "https" else ("pass" if "max-age" in value else "fail"), value=value))
        elif name == "x-content-type-options":
            rows.append(_check(f"header.{name}", "pass" if value.lower() == "nosniff" else "fail", value=value))
        elif name == "x-frame-options":
            framed = bool(value) or "frame-ancestors" in headers.get("content-security-policy", "")
            rows.append(_check("header.frame_protection", "pass" if framed else "fail", value=value))
        else:
            rows.append(_check(f"header.{name}", "pass" if value else "fail", value=value))
    return rows


def _run(url: str, strict: bool) -> dict:
    scheme, host, port, path = _target(url)
    checks: list[dict] = []
    try:
        page = _fetch(scheme, host, port, path, strict)
    except ssl.SSLCertVerificationError as exc:
        checks.append(_check("tls.trusted", "fail", reason=str(exc.verify_message or exc.reason or "")))
        try:
            page = _fetch(scheme, host, port, path, False)
        except (OSError, http.client.HTTPException, ssl.SSLError) as inner:
            checks.insert(0, _check("reachable", "fail", reason=type(inner).__name__))
            return _summary(url, checks)
    except (OSError, http.client.HTTPException, ssl.SSLError) as exc:
        checks.append(_check("reachable", "fail", reason=type(exc).__name__))
        return _summary(url, checks)
    else:
        if scheme == "https":
            checks.append(_check("tls.trusted", "pass" if strict else "not_run"))
    checks.insert(0, _check("reachable", "pass" if page["status"] < 500 else "fail", http_status=page["status"], elapsed_ms=page["elapsed_ms"]))
    if scheme == "http":
        target = page["location"].lower()
        checks.append(_check("redirect.https", "pass" if page["status"] in REDIRECTS and target.startswith("https://") else "fail", http_status=page["status"], location=page["location"]))
    if scheme == "https":
        try:
            cert = _certificate(host, port)
            expiry = "fail" if cert["days_left"] < 0 else "warn" if cert["days_left"] <= EXPIRY_WARN_DAYS else "pass"
            checks.append(_check("tls.expiry", expiry, days_left=cert["days_left"]))
            checks.append(_check("tls.protocol", "pass" if cert["protocol"] in ("TLSv1.2", "TLSv1.3") else "fail", protocol=cert["protocol"]))
        except (OSError, ssl.SSLError, ValueError) as exc:
            checks.append(_check("tls.expiry", "not_run", reason=type(exc).__name__))
    checks.extend(_header_checks(scheme, page["headers"]))
    return _summary(url, checks)


def _summary(url: str, checks: list[dict]) -> dict:
    counts = {"pass": 0, "warn": 0, "fail": 0, "not_run": 0}
    for row in checks:
        counts[row["status"]] += 1
    return {"url": url, "checks": checks, "summary": counts, "verified": counts["fail"] == 0 and counts["not_run"] == 0 and counts["pass"] > 0}


async def verify_site(url: str, strict_tls: bool = True) -> dict:
    return await asyncio.to_thread(_run, url, strict_tls)
