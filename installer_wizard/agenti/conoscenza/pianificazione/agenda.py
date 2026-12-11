import asyncio
import json
import os
import re
import secrets
import tempfile
from datetime import datetime, timedelta
from pathlib import Path
from urllib.parse import urljoin, urlsplit

import httpx

from config import STATE_DIR, env_get

from agenti.authz.principal import current
from agenti.research.safeweb import WebError, check

SLUG = re.compile(r"^[a-z0-9][a-z0-9_-]{0,63}$")
NAME = re.compile(r"^[\w .'-]{1,40}$")
MAX_CALENDARS = 8
MAX_ICS = 4 * 1024 * 1024
TIMEOUT = 15.0
TYPES = ("text/calendar", "text/plain", "application/octet-stream", "application/ics")
_locks: dict[str, asyncio.Lock] = {}


class AgendaUnavailable(Exception):
    pass


class AgendaRefused(Exception):
    pass


def binary() -> str:
    return env_get("NUXIVA_AGENDA_BIN", "/opt/nuxiva-native/bin/nuxiva-agenda")


def root() -> Path:
    base = Path(env_get("NUXIVA_AGENDA_DATA", "") or STATE_DIR / "agenda")
    base.mkdir(mode=0o700, parents=True, exist_ok=True)
    if base.is_symlink() or not base.is_dir():
        raise AgendaUnavailable("agenda.storage_unsafe")
    return base


def person() -> str:
    slug = (current.get().slug or "ospite").lower()
    return slug if SLUG.match(slug) else "ospite"


def masked(url: str) -> str:
    parts = urlsplit(url)
    return f"{parts.scheme}://{parts.hostname}/…"


def load(slug: str) -> list[dict]:
    try:
        fd = os.open(root() / f"{slug}.json", os.O_RDONLY | os.O_NOFOLLOW)
    except FileNotFoundError:
        return []
    with os.fdopen(fd, "rb") as handle:
        raw = handle.read(65536)
    try:
        data = json.loads(raw)
    except (UnicodeDecodeError, json.JSONDecodeError):
        raise AgendaRefused("agenda.sources_corrupted")
    return [d for d in data if isinstance(d, dict) and isinstance(d.get("url"), str)][:MAX_CALENDARS] if isinstance(data, list) else []


def save(slug: str, sources: list[dict]) -> None:
    folder = root()
    fd, temp = tempfile.mkstemp(prefix=f".{slug}.", dir=folder)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(sources, handle, ensure_ascii=False)
        os.chmod(temp, 0o600)
        os.replace(temp, folder / f"{slug}.json")
    except BaseException:
        Path(temp).unlink(missing_ok=True)
        raise


async def add_source(name: str, url: str) -> int:
    clean = url.strip().replace("webcal://", "https://", 1)
    if not clean.startswith("https://") or not NAME.match(name.strip()):
        raise AgendaRefused("agenda.source_invalid")
    try:
        await check(clean)
    except WebError:
        raise AgendaRefused("agenda.source_blocked")
    slug = person()
    async with _locks.setdefault(slug, asyncio.Lock()):
        sources = [s for s in load(slug) if s.get("name") != name.strip()]
        if len(sources) >= MAX_CALENDARS:
            raise AgendaRefused("agenda.too_many_sources")
        sources.append({"name": name.strip(), "url": clean})
        save(slug, sources)
    return len(sources)


async def download(url: str) -> str:
    current_url = url
    async with httpx.AsyncClient(timeout=TIMEOUT, follow_redirects=False, headers={"Accept": "text/calendar"}) as client:
        for _ in range(4):
            await check(current_url)
            async with client.stream("GET", current_url) as response:
                if response.status_code in (301, 302, 303, 307, 308) and response.headers.get("location"):
                    current_url = urljoin(current_url, response.headers["location"])
                    if not current_url.startswith("https://"):
                        raise AgendaRefused("agenda.source_blocked")
                    continue
                kind = response.headers.get("content-type", "").split(";")[0].strip().lower()
                if response.status_code >= 400 or (kind and not kind.startswith(TYPES)):
                    raise AgendaUnavailable("agenda.source_unreachable")
                body = bytearray()
                async for chunk in response.aiter_bytes():
                    body.extend(chunk)
                    if len(body) > MAX_ICS:
                        raise AgendaRefused("agenda.source_too_large")
                return body.decode("utf-8", errors="replace")
    raise AgendaUnavailable("agenda.source_unreachable")


async def calendars() -> list[str]:
    sources = load(person())
    if not sources:
        raise AgendaRefused("agenda.no_sources")
    texts = await asyncio.gather(*(download(s["url"]) for s in sources), return_exceptions=True)
    good = [t for t in texts if isinstance(t, str)]
    if not good:
        raise AgendaUnavailable("agenda.source_unreachable")
    return good


async def call(job: dict) -> dict:
    exe = binary()
    if not os.path.isabs(exe) or not os.access(exe, os.X_OK):
        raise AgendaUnavailable("agenda.binary_missing")
    process = await asyncio.create_subprocess_exec(
        exe, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL,
        env={"LANG": "C.UTF-8"}, close_fds=True)
    try:
        out, _ = await asyncio.wait_for(process.communicate(json.dumps(job).encode("utf-8")), TIMEOUT)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
        raise AgendaUnavailable("agenda.timeout")
    try:
        reply = json.loads(out[: 8 << 20])
    except (UnicodeDecodeError, json.JSONDecodeError):
        raise AgendaUnavailable("agenda.reply_malformed")
    if not isinstance(reply, dict) or process.returncode != 0 or reply.get("status") != "success":
        raise AgendaRefused(str(reply.get("error", "agenda.failed"))[:120] if isinstance(reply, dict) else "agenda.failed")
    return reply


def window(days: int) -> dict:
    now = datetime.now().astimezone()
    span = max(1, min(int(days or 7), 60))
    offset = int((now.utcoffset() or timedelta()).total_seconds() // 60)
    start = now.replace(second=0, microsecond=0)
    return {"from": start.strftime("%Y-%m-%dT%H:%M"), "to": (start + timedelta(days=span)).strftime("%Y-%m-%dT%H:%M"),
            "utc_offset_minutes": offset}


def new_uid() -> str:
    return f"{secrets.token_hex(12)}@nuxiva"
