from dataclasses import dataclass
from urllib.parse import urljoin

import httpx

from agenti.desktop.media.guard import MediaError, target

MAX_HOPS = 3
TIMEOUT = 8.0
REDIRECTS = {301, 302, 303, 307, 308}
HEADERS = {"User-Agent": "Mozilla/5.0 (compatible; Nuxiva-Viewer/1.0)", "Accept-Language": "it,en;q=0.7",
           "Accept-Encoding": "identity"}


@dataclass(frozen=True, slots=True)
class Download:
    url: str
    host: str
    kind: str
    charset: str
    body: bytes


async def _read(response: httpx.Response, limit: int) -> bytes:
    declared = response.headers.get("content-length", "")
    if declared.isdigit() and int(declared) > limit:
        raise MediaError("too_large")
    chunks, size = [], 0
    async for chunk in response.aiter_bytes():
        size += len(chunk)
        if size > limit:
            raise MediaError("too_large")
        chunks.append(chunk)
    return b"".join(chunks)


async def get(url: str, accept: tuple[str, ...], limit: int, resolver=None, transport=None) -> Download:
    current = url
    async with httpx.AsyncClient(timeout=TIMEOUT, follow_redirects=False, trust_env=False,
                                 transport=transport) as client:
        for _ in range(MAX_HOPS + 1):
            spot = await target(current, resolver)
            request = client.build_request("GET", spot.pinned, headers={**HEADERS, "Host": spot.host},
                                           extensions={"sni_hostname": spot.host})
            try:
                response = await client.send(request, stream=True)
            except httpx.HTTPError:
                raise MediaError("unreachable")
            try:
                if response.status_code in REDIRECTS and response.headers.get("location"):
                    current = urljoin(spot.url, response.headers["location"])
                    continue
                if response.status_code >= 400:
                    raise MediaError("unreachable")
                kind, _, rest = response.headers.get("content-type", "").partition(";")
                kind = kind.strip().lower()
                if not kind.startswith(accept):
                    raise MediaError("bad_type")
                charset = rest.split("charset=")[-1].strip(" \"'").lower() if "charset=" in rest else ""
                try:
                    body = await _read(response, limit)
                except httpx.HTTPError:
                    raise MediaError("unreachable")
                return Download(spot.url, spot.host, kind, charset, body)
            finally:
                await response.aclose()
    raise MediaError("too_many_redirects")
