import ipaddress
import json
from typing import AsyncGenerator
from urllib.parse import urlsplit

import httpx

CPU_REF = "cpu:engine"
HEALTH_TIMEOUT = 2.0
REQUEST_TIMEOUT = httpx.Timeout(300.0, connect=5.0)


class EngineUnavailable(RuntimeError):
    pass


def is_cpu_ref(ref: str) -> bool:
    return ref == CPU_REF


def loopback_url(url: str) -> str:
    parts = urlsplit(url)
    host = parts.hostname or ""
    if parts.scheme != "http" or not parts.port:
        raise EngineUnavailable("url")
    try:
        if not ipaddress.ip_address(host).is_loopback:
            raise EngineUnavailable("host")
    except ValueError as exc:
        if host != "localhost":
            raise EngineUnavailable("host") from exc
    shown = f"[{host}]" if ":" in host else host
    return f"{parts.scheme}://{shown}:{parts.port}"


def body_for(messages: list[dict], temperature: float, max_tokens: int, stream: bool) -> dict:
    return {"messages": messages, "temperature": temperature, "max_tokens": max_tokens, "stream": stream}


async def healthy(base_url: str) -> bool:
    try:
        async with httpx.AsyncClient(timeout=HEALTH_TIMEOUT) as client:
            res = await client.get(f"{loopback_url(base_url)}/health")
            return res.status_code == 200
    except (httpx.HTTPError, EngineUnavailable):
        return False


async def complete(base_url: str, messages: list[dict], temperature: float, max_tokens: int) -> tuple[str, int]:
    url = f"{loopback_url(base_url)}/v1/chat/completions"
    try:
        async with httpx.AsyncClient(timeout=REQUEST_TIMEOUT) as client:
            res = await client.post(url, json=body_for(messages, temperature, max_tokens, False))
            res.raise_for_status()
            data = res.json()
    except (httpx.HTTPError, ValueError) as exc:
        raise EngineUnavailable(type(exc).__name__) from exc
    try:
        message = data["choices"][0]["message"]
    except (KeyError, IndexError, TypeError) as exc:
        raise EngineUnavailable("shape") from exc
    return str(message.get("content") or ""), int((data.get("usage") or {}).get("completion_tokens") or 0)


async def chunks(base_url: str, messages: list[dict], temperature: float, max_tokens: int) -> AsyncGenerator[str, None]:
    url = f"{loopback_url(base_url)}/v1/chat/completions"
    try:
        async with httpx.AsyncClient(timeout=REQUEST_TIMEOUT) as client:
            async with client.stream("POST", url, json=body_for(messages, temperature, max_tokens, True)) as response:
                response.raise_for_status()
                async for line in response.aiter_lines():
                    if not line.startswith("data:"):
                        continue
                    payload = line[5:].strip()
                    if payload == "[DONE]":
                        return
                    try:
                        delta = json.loads(payload)["choices"][0]["delta"]
                    except (ValueError, KeyError, IndexError, TypeError):
                        continue
                    piece = delta.get("content") or ""
                    if piece:
                        yield piece
    except httpx.HTTPError as exc:
        raise EngineUnavailable(type(exc).__name__) from exc
