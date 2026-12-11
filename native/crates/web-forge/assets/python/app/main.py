import time
from collections import defaultdict, deque
from pathlib import Path

from fastapi import FastAPI, HTTPException, Request
from fastapi.responses import FileResponse, JSONResponse
from pydantic import BaseModel, ConfigDict, EmailStr, Field

SITE = Path(__file__).resolve().parent.parent / "site"
MAX_BODY = 16 * 1024
WINDOW = 60.0
LIMIT = 5
HEADERS = {
    "Content-Security-Policy": "default-src 'none'; style-src 'self'; img-src 'self' https:; font-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
    "Strict-Transport-Security": "max-age=63072000; includeSubDomains",
    "X-Content-Type-Options": "nosniff",
    "Referrer-Policy": "no-referrer",
    "Permissions-Policy": "camera=(), microphone=(), geolocation=()",
    "Cross-Origin-Opener-Policy": "same-origin",
    "Cross-Origin-Resource-Policy": "same-origin",
}
PAGES = {p.stem: p for p in SITE.glob("*.html")}
ASSETS = {p.name: p for p in SITE.iterdir() if p.is_file() and p.suffix in {".css", ".txt", ".xml"}}

app = FastAPI(title="{{NAME}}", docs_url=None, redoc_url=None, openapi_url=None)
hits: dict[str, deque[float]] = defaultdict(deque)


class Contact(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)
    name: str = Field(min_length=1, max_length=100)
    email: EmailStr
    message: str = Field(min_length=1, max_length=5000)


@app.middleware("http")
async def harden(request: Request, call_next):
    length = request.headers.get("content-length")
    if length and (not length.isdigit() or int(length) > MAX_BODY):
        return JSONResponse({"error": "payload_too_large"}, status_code=413, headers=HEADERS)
    response = await call_next(request)
    for key, value in HEADERS.items():
        response.headers.setdefault(key, value)
    return response


def allowed(client: str) -> bool:
    now = time.monotonic()
    window = hits[client]
    while window and now - window[0] > WINDOW:
        window.popleft()
    if len(window) >= LIMIT:
        return False
    window.append(now)
    return True


@app.get("/api/health")
async def health() -> dict[str, str]:
    return {"status": "ok"}


@app.post("/api/contact", status_code=202)
async def contact(request: Request, body: Contact) -> dict[str, str]:
    client = request.client.host if request.client else "unknown"
    if not allowed(client):
        raise HTTPException(status_code=429, detail="too_many_requests")
    return {"status": "received"}


@app.get("/")
async def home() -> FileResponse:
    return FileResponse(PAGES["index"])


@app.get("/{name}")
async def static(name: str) -> FileResponse:
    if name in ASSETS:
        return FileResponse(ASSETS[name])
    page = PAGES.get(name.removesuffix(".html"))
    if page is None:
        raise HTTPException(status_code=404, detail="not_found")
    return FileResponse(page)
