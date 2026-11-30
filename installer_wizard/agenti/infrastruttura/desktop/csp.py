import logging

from fastapi import APIRouter, Request, Response

from access import require_display

log = logging.getLogger("nuxiva.display_csp")
public_routes = APIRouter()

REPORT_PATH = "/api/display/csp-report"
MAX_REPORT = 4096
SEEN_LIMIT = 64
_seen: set[str] = set()

POLICY = "; ".join((
    "default-src 'self'",
    "script-src 'self' 'wasm-unsafe-eval' blob:",
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data: blob:",
    "media-src 'self' blob: data: mediastream:",
    "font-src 'self' data:",
    "connect-src 'self' ws: wss: blob: data:",
    "worker-src 'self' blob:",
    "frame-src 'self' blob: https:",
    "object-src 'none'",
    "base-uri 'none'",
    "form-action 'self'",
    "frame-ancestors 'self'",
    f"report-uri {REPORT_PATH}",
))


def headers() -> dict[str, str]:
    return {"Content-Security-Policy-Report-Only": POLICY, "X-Content-Type-Options": "nosniff",
            "Referrer-Policy": "no-referrer"}


def _clean(value, limit: int = 160) -> str:
    return "".join(c for c in str(value)[:limit] if c.isprintable())


@public_routes.post(REPORT_PATH)
async def csp_report(request: Request):
    require_display(request, "Solo dal display")
    raw = await request.body()
    if len(raw) > MAX_REPORT:
        return Response(status_code=204)
    try:
        import json
        body = json.loads(raw)
        item = body.get("csp-report", body) if isinstance(body, dict) else {}
        key = f"{_clean(item.get('violated-directive'), 60)}|{_clean(item.get('blocked-uri'), 120)}"
    except (ValueError, AttributeError):
        return Response(status_code=204)
    if key not in _seen and len(_seen) < SEEN_LIMIT:
        _seen.add(key)
        log.warning("CSP display (segnalazione): %s", key)
    return Response(status_code=204)
