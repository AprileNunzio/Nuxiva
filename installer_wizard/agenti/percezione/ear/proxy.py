import asyncio
import json
import logging
from typing import Any

import websockets
from fastapi import WebSocket, WebSocketDisconnect

import auth
from agenti.authz.heard import heard
from agenti.ear import room_capture
from agenti.ear.remote_input import input_allowed, local_input, origin_matches

logger = logging.getLogger("nuxiva.ear.proxy")
UPSTREAM = "ws://127.0.0.1:8093"
MAX_MESSAGE = 2 ** 22
MAX_REMOTE_AUDIO = 64 * 1024
DENIED = 4401
REMOTE_CONTROLS = frozenset({"listen", "followup", "speaking", "mic_adjusted",
                             "transcribe_start", "transcribe_end", "cancel"})


def _node_allowed(socket: WebSocket) -> bool:
    node_id = socket.headers.get("x-nuxiva-node", "")
    if not node_id:
        return False
    from agenti.nodes.registry import registry
    try:
        registry.authenticate(node_id, socket.headers.get("authorization", "").removeprefix("Bearer ").strip())
    except PermissionError:
        return False
    return True


def allowed(socket: WebSocket) -> bool:
    if socket.headers.get("origin") and not (local_input(socket) or origin_matches(socket, "https")):
        return False
    peer = socket.client.host if socket.client else ""
    cookies = getattr(socket, "cookies", {}) or {}
    qparams = getattr(socket, "query_params", {}) or {}
    tokens = (
        cookies.get(auth.SESSION_COOKIE),
        cookies.get(auth.DISPLAY_COOKIE),
        qparams.get("token"),
        qparams.get("session"),
    )
    return (peer in ("127.0.0.1", "::1", "localhost") or any(bool(auth.verify(t)) for t in tokens if t)
            or _node_allowed(socket))


async def _up(client: Any, upstream: Any) -> None:
    while True:
        message = await client.receive()
        if message["type"] == "websocket.disconnect":
            return
        if message.get("bytes") is not None:
            if isinstance(client, WebSocket) and not input_allowed(client, _node_allowed(client)):
                await client.close(code=4403)
                return
            if (isinstance(client, WebSocket) and not local_input(client)
                    and (len(message["bytes"]) > MAX_REMOTE_AUDIO or len(message["bytes"]) % 2)):
                await client.close(code=1009)
                return
            await upstream.send(message["bytes"])
        elif message.get("text") is not None:
            if isinstance(client, WebSocket) and not local_input(client):
                if not _remote_control_allowed(client, message["text"]):
                    continue
            await upstream.send(message["text"])


def _remote_control_allowed(client: WebSocket, text: str) -> bool:
    if len(text) > 4096:
        return False
    try:
        message = json.loads(text)
    except (ValueError, RecursionError):
        return False
    kind = message.get("type") if isinstance(message, dict) else None
    return kind == "client" or (isinstance(kind, str) and kind in REMOTE_CONTROLS
                                and input_allowed(client, _node_allowed(client)))


async def _down(client: Any, upstream: Any, device: str) -> None:
    source = object()
    async for message in upstream:
        if isinstance(message, bytes):
            await client.send_bytes(message)
        else:
            if not room_capture.accepts(device, source, message):
                continue
            heard.tap(message, device)
            await client.send_text(message)


def device_of(socket: Any) -> str:
    node_id = socket.headers.get("x-nuxiva-node", "") if hasattr(socket, "headers") else ""
    if node_id and _node_allowed(socket):
        return f"node:{node_id}"
    return "mic:local" if local_input(socket) else "mic:remote"


async def pump(client: Any, upstream: Any, device: str = "mic:local") -> None:
    tasks = [asyncio.create_task(_up(client, upstream)), asyncio.create_task(_down(client, upstream, device))]
    try:
        await asyncio.wait(tasks, return_when=asyncio.FIRST_COMPLETED)
    finally:
        for task in tasks:
            task.cancel()
        await asyncio.gather(*tasks, return_exceptions=True)


async def proxy(socket: WebSocket) -> None:
    if not allowed(socket):
        await socket.close(code=DENIED)
        return
    await socket.accept()
    try:
        async with websockets.connect(UPSTREAM, max_size=MAX_MESSAGE) as upstream:
            await pump(socket, upstream, device_of(socket))
    except (OSError, websockets.WebSocketException, WebSocketDisconnect, RuntimeError) as exc:
        logger.info("ear proxy closed: %s", exc)
    try:
        await socket.close()
    except (RuntimeError, WebSocketDisconnect):
        return
