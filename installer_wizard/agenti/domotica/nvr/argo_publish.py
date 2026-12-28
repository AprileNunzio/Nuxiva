import asyncio
import logging
import ssl
import time

from agenti.nvr import argo

log = logging.getLogger("nuxiva.nvr.argo_publish")
EVERY_S = 5.0
MAX_BACKOFF_S = 120.0


def plan(since_ms: int) -> list[dict]:
    data = argo._run(["publish-plan", "--state", str(argo.STATE), str(max(0, int(since_ms)))])
    messages = data.get("messages", [])
    return [m for m in messages if isinstance(m, dict) and isinstance(m.get("topic"), str) and isinstance(m.get("payload"), str)]


async def run(get_settings) -> None:
    try:
        import aiomqtt
    except ImportError:
        return
    since = int(time.time() * 1000)
    delay = 2.0
    while True:
        settings = get_settings()
        try:
            enabled = bool(argo.available() and settings.get("mqtt_host") and (await asyncio.to_thread(argo.get_settings)).get("integration", {}).get("mqtt"))
        except argo.ArgoError:
            enabled = False
        if not enabled:
            await asyncio.sleep(EVERY_S * 6)
            continue
        try:
            tls = ssl.create_default_context() if settings.get("mqtt_tls") else None
            async with aiomqtt.Client(hostname=settings["mqtt_host"], port=int(settings["mqtt_port"]), username=settings.get("mqtt_user") or None,
                                      password=settings.get("mqtt_password") or None, tls_context=tls,
                                      identifier=f"nuxiva-argo-{int(time.time())}") as client:
                delay = 2.0
                while True:
                    messages = await asyncio.to_thread(plan, since)
                    for message in messages:
                        await client.publish(message["topic"], message["payload"].encode("utf-8"), retain=bool(message.get("retain")))
                    if messages:
                        since = int(time.time() * 1000)
                    await asyncio.sleep(EVERY_S)
        except asyncio.CancelledError:
            raise
        except (OSError, argo.ArgoError, ValueError) as exc:
            log.warning("NVR Argo: pubblicazione MQTT non riuscita (%s), nuovo tentativo tra %.0f s", type(exc).__name__, delay)
        except Exception as exc:
            log.warning("NVR Argo: errore MQTT (%s)", type(exc).__name__)
        await asyncio.sleep(delay)
        delay = min(delay * 2, MAX_BACKOFF_S)
