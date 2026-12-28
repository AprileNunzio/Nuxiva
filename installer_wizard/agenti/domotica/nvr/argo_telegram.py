import asyncio
import json
import logging
import time
import urllib.error
import urllib.request

from agenti.nvr import argo

log = logging.getLogger("nuxiva.nvr.argo_telegram")
EVERY_S = 6.0
IDLE_S = 30.0
MAX_BACKOFF_S = 300.0
TIMEOUT_S = 10.0
API = "https://api.telegram.org/bot{token}/sendMessage"


def plan(since_ms: int) -> dict:
    data = argo._run(["telegram-plan", "--state", str(argo.STATE), str(max(0, int(since_ms)))])
    if not data.get("enabled"):
        return {"enabled": False}
    token, chat, texts = data.get("token"), data.get("chat"), data.get("texts")
    if not (isinstance(token, str) and argo.TOKEN.fullmatch(token) and isinstance(chat, str) and argo.CHAT.fullmatch(chat)):
        return {"enabled": False}
    clean = [t for t in texts if isinstance(t, str) and 0 < len(t) <= 200] if isinstance(texts, list) else []
    return {"enabled": True, "token": token, "chat": chat, "texts": clean}


def send(token: str, chat: str, text: str) -> None:
    body = json.dumps({"chat_id": chat, "text": text, "disable_web_page_preview": True}).encode()
    request = urllib.request.Request(API.format(token=token), data=body, method="POST", headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=TIMEOUT_S) as response:
        if response.status != 200:
            raise OSError("telegram")


async def run() -> None:
    since = int(time.time() * 1000)
    delay = EVERY_S
    while True:
        if not argo.available():
            await asyncio.sleep(IDLE_S)
            continue
        try:
            current = await asyncio.to_thread(plan, since)
            if not current["enabled"]:
                await asyncio.sleep(IDLE_S)
                continue
            for text in current["texts"]:
                await asyncio.to_thread(send, current["token"], current["chat"], text)
            if current["texts"]:
                since = int(time.time() * 1000)
            delay = EVERY_S
        except asyncio.CancelledError:
            raise
        except (OSError, urllib.error.URLError, argo.ArgoError, ValueError) as exc:
            log.warning("NVR Argo: invio Telegram non riuscito (%s)", type(exc).__name__)
            delay = min(delay * 2, MAX_BACKOFF_S)
        await asyncio.sleep(delay)
