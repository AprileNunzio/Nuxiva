import asyncio
import json
import logging
from contextvars import ContextVar

import httpx

from config import CORE_URL
from core_client import core

sink: ContextVar[asyncio.Queue | None] = ContextVar("nuxiva_stream_sink", default=None)
PREFIX = "data: "


class Race:
    def __init__(self) -> None:
        self.owner: int | None = None
        self.claimed = asyncio.Event()

    def admits(self, lane: int) -> bool:
        if self.owner is None:
            self.owner = lane
            self.claimed.set()
        return self.owner == lane


race: ContextVar[Race | None] = ContextVar("nuxiva_stream_race", default=None)
lane: ContextVar[int | None] = ContextVar("nuxiva_stream_lane", default=None)


class StreamFailed(ValueError):
    pass


def active() -> bool:
    return sink.get() is not None


def push(event: dict) -> None:
    queue = sink.get()
    if queue is None:
        return
    current, mine = race.get(), lane.get()
    if event.get("type") == "token" and current is not None and mine is not None and not current.admits(mine):
        return
    queue.put_nowait(event)


def token(text: str) -> None:
    if text:
        push({"type": "token", "t": text})


async def core_stream(payload: dict) -> dict:
    text, model, agent = [], "", ""
    async with httpx.AsyncClient(timeout=httpx.Timeout(240.0, connect=10.0)) as client:
        for attempt in range(2):
            headers = {"Authorization": f"Bearer {await core._token(client)}", "Accept": "text/event-stream"}
            async with client.stream("POST", f"{CORE_URL}/api/v1/conversation/stream", json=payload, headers=headers) as resp:
                if resp.status_code == 401 and attempt == 0:
                    core.token = ""
                    continue
                resp.raise_for_status()
                async for line in resp.aiter_lines():
                    if not line.startswith(PREFIX):
                        continue
                    event = json.loads(line[len(PREFIX):])
                    if "error" in event:
                        raise StreamFailed(str(event["error"]))
                    if event.get("t"):
                        text.append(event["t"])
                        push({"type": "token", "t": event["t"]})
                    if event.get("done"):
                        model, agent = str(event.get("model") or ""), str(event.get("agent") or "")
            break
    if not text:
        raise StreamFailed("risposta vuota")
    return {"agent_id": agent or "nuxiva_conversation", "speech_output": "".join(text), "result_data": {"model": model}}


def failure(exc: Exception, text: str = "") -> dict:
    from fastapi import HTTPException
    from state import store
    if isinstance(exc, HTTPException):
        return {"type": "error", "status": exc.status_code, "detail": str(exc.detail)}
    logging.getLogger("nuxiva.chat").error("Turno di chat interrotto: %s", text[:120], exc_info=exc)
    store.event("ERROR", f"Turno di chat interrotto: {type(exc).__name__}: {str(exc)[:200]}", "chat")
    return {"type": "error", "status": 500, "detail": type(exc).__name__}
