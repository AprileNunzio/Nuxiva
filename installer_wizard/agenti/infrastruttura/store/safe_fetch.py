from __future__ import annotations

from urllib.parse import urljoin

import httpx

from agenti.store.netguard import Resolver, UnsafeUrl, is_public_address, resolve_public_https

MAX_REDIRECTS = 3
CONNECT_TIMEOUT_S = 5.0
TOTAL_TIMEOUT_S = 30.0


class FetchError(RuntimeError):
    pass


def _peer_is_public(response: httpx.Response) -> bool:
    stream = response.extensions.get("network_stream")
    if stream is None:
        return True
    addr = stream.get_extra_info("server_addr")
    if not addr:
        return True
    return is_public_address(str(addr[0]))


async def fetch_bytes(
    url: str,
    max_bytes: int,
    *,
    resolver: Resolver | None = None,
    transport: httpx.AsyncBaseTransport | None = None,
    accept: str = "*/*",
) -> bytes:
    current = url
    timeout = httpx.Timeout(TOTAL_TIMEOUT_S, connect=CONNECT_TIMEOUT_S)
    async with httpx.AsyncClient(follow_redirects=False, trust_env=False, timeout=timeout, transport=transport, headers={"Accept": accept, "User-Agent": "nuxiva-store"}) as client:
        for _ in range(MAX_REDIRECTS + 1):
            try:
                current, _addresses = resolve_public_https(current, resolver)
            except UnsafeUrl as exc:
                raise FetchError(f"unsafe_url:{exc}") from exc
            try:
                async with client.stream("GET", current) as response:
                    if not _peer_is_public(response):
                        raise FetchError("unsafe_peer_address")
                    if response.status_code in (301, 302, 303, 307, 308):
                        location = response.headers.get("location")
                        if not location:
                            raise FetchError("redirect_without_location")
                        current = urljoin(current, location)
                        continue
                    if response.status_code != 200:
                        raise FetchError(f"http_status:{response.status_code}")
                    declared = response.headers.get("content-length")
                    if declared and declared.isdigit() and int(declared) > max_bytes:
                        raise FetchError("response_too_large")
                    chunks: list[bytes] = []
                    total = 0
                    async for chunk in response.aiter_bytes():
                        total += len(chunk)
                        if total > max_bytes:
                            raise FetchError("response_too_large")
                        chunks.append(chunk)
                    return b"".join(chunks)
            except httpx.HTTPError as exc:
                raise FetchError(f"network_error:{type(exc).__name__}") from exc
        raise FetchError("too_many_redirects")
