import asyncio
import json

import httpx
import display_events
from state import store

from agenti.automations.bus import bus


class ActionError(RuntimeError):
    pass


def _desk():
    from agenti.desktop.desk import desk
    return desk


def _list(value) -> list[str]:
    if isinstance(value, list):
        return [str(v).strip() for v in value if str(v).strip()]
    return [v.strip() for v in str(value or "").replace("\n", ",").split(",") if v.strip()]


def _json(value) -> dict:
    if isinstance(value, dict):
        return value
    if not value:
        return {}
    try:
        out = json.loads(value)
    except ValueError:
        raise ActionError("parametri JSON non validi")
    if not isinstance(out, dict):
        raise ActionError("i parametri JSON devono essere un oggetto")
    return out


def say(text: str, run, force: bool = False, icon: str = "🔊") -> str:
    if not force and bus.states.quiet():
        return "non detto: orario di silenzio"
    _desk().show("notice", {"icon": icon, "title": run.name, "text": text[:300], "announce": True, "speak": text},
                 key=f"auto:{run.id}:{len(run.trace)}", ttl=40)
    return f"detto: «{text[:120]}»"


async def ha(a: dict, run) -> str:
    service = str(a.get("service") or "")
    if "." not in service:
        raise ActionError("servizio non valido: usa dominio.servizio, es. light.turn_on")
    domain, name = service.split(".", 1)
    entities = _list(a.get("entity"))
    from agenti.home_assistant.home import brain
    if not brain.online:
        raise ActionError("Home Assistant non è collegato")
    data = _json(a.get("data"))
    try:
        from agenti.habits.feedback import feedback
        from agenti.twin.model import predicted_state
        ctx = feedback.context_now()
        skipped = [e for e in entities if e != "all" and feedback.suppressed(
            "automation", run.automation, e, predicted_state(e, name, data, (brain.states.get(e) or {}).get("state")) or "", ctx)]
    except Exception:
        skipped = []
    entities = [e for e in entities if e not in skipped]
    if skipped and not entities:
        return f"{service} saltato: l'utente lo ha annullato spesso in queste condizioni ({', '.join(skipped)})"
    plan = {"calls": [{"domain": domain, "service": name, "entity_ids": entities, "data": data}],
            "origin": {"kind": "automation", "id": run.automation}}
    try:
        from agenti.habits.service import habits
        habits.mark_commanded(entities if "all" not in entities else [])
    except Exception:
        pass
    result = await brain.execute(plan, f"automazione «{run.name}»", "automazione")
    if not result.get("ok"):
        raise ActionError("; ".join(result.get("errors") or ["comando non riuscito"]))
    return f"{service} su {', '.join(entities) or 'nessun dispositivo'} ({result.get('ms')} ms)"


async def speak(a: dict, run) -> str:
    return say(str(a.get("text") or ""), run, bool(a.get("force")))


async def notify(a: dict, run) -> str:
    text, title = str(a.get("text") or ""), str(a.get("title") or run.name)
    channels = a.get("channels") or ["display"]
    done = []
    if "display" in channels:
        _desk().show("notice", {"icon": "🔔", "title": title, "text": text[:400]}, key=f"auto:{run.id}:n{len(run.trace)}", ttl=120)
        done.append("display")
    if "voice" in channels:
        done.append(say(text, run))
    if "telegram" in channels:
        try:
            from agenti.telegram.bot import bot
            await bot.notify(f"🔔 {title}\n{text}")
            done.append("telegram")
        except Exception as exc:
            done.append(f"telegram non riuscito: {exc}")
    if "email" in channels:
        to = _list(a.get("to"))
        if not to:
            raise ActionError("manca il destinatario dell'email")
        from agenti.agent.mailer import send
        done.append(await send(to, title, text, []))
    return "; ".join(done)


async def widget(a: dict, run) -> str:
    wid = str(a.get("widget") or "")
    desk = _desk()
    if wid not in desk.widgets:
        raise ActionError(f"widget sconosciuto «{wid}»")
    ttl = float(a["ttl"]) if a.get("ttl") else None
    desk.show(wid, _json(a.get("data")), key=f"auto:{run.automation}:{wid}", ttl=ttl)
    return f"widget {wid} mostrato"


async def tv(a: dict, run) -> str:
    from agenti.tv import targets
    from agenti.tv.store import tv_store
    channel = tv_store.find(str(a.get("channel") or ""))
    if not channel:
        raise ActionError(f"canale «{a.get('channel')}» non trovato nelle playlist")
    try:
        return f"{channel['name']} " + await targets.play(channel, str(a.get("target") or "display"), f"automazione {run.name}")
    except targets.TargetError as exc:
        raise ActionError(str(exc)) from exc


async def holo(a: dict, run) -> str:
    action = {k: a[k] for k in ("express", "play", "tint") if a.get(k)}
    if a.get("accessory"):
        action["accessory"] = {"name": a["accessory"], "state": True}
    if not action:
        return "niente da fare"
    display_events.holo(action)
    return "ologramma: " + ", ".join(action)


async def sound(a: dict, run) -> str:
    try:
        from agenti.sounds.policy import policy
    except ImportError:
        raise ActionError("suoni non disponibili")
    return policy.play(str(a.get("name") or ""), bool(a.get("force")), reason=f"automazione «{run.name}»")


async def agent(a: dict, run) -> str:
    from agenti.agent.agent import agent as nuxiva_agent
    steps: list[dict] = []
    result = await nuxiva_agent.run(str(a.get("prompt") or ""), steps, auto=f"Automazione: {run.name}",
                                    trusted=bool(a.get("trusted")))
    if a.get("store"):
        run.vars[str(a["store"])] = result
    return result[:400]


async def email(a: dict, run) -> str:
    from agenti.agent.mailer import send
    from agenti.agent.paths import resolve
    files = []
    for p in _list(a.get("attachments")):
        path = resolve(p)
        if not path.exists():
            raise ActionError(f"allegato non trovato: {p}")
        files.append(path)
    return await send(_list(a.get("to")), str(a.get("subject") or run.name), str(a.get("body") or ""), files)


async def http(a: dict, run) -> str:
    method, url = str(a.get("method") or "GET").upper(), str(a.get("url") or "")
    if not url.startswith(("http://", "https://")):
        raise ActionError("indirizzo non valido")
    body = _json(a.get("body")) if a.get("body") else None
    async with httpx.AsyncClient(timeout=20, follow_redirects=True) as client:
        r = await client.request(method, url, json=body)
    try:
        payload = r.json()
    except ValueError:
        payload = r.text[:4000]
    if a.get("store"):
        run.vars[str(a["store"])] = payload
    if r.status_code >= 400:
        raise ActionError(f"risposta {r.status_code}")
    return f"{method} {url} → {r.status_code}"


async def event(a: dict, run) -> str:
    bus.emit(str(a.get("name") or "custom"), {**_json(a.get("data")), "from_automation": run.automation})
    return f"evento {a.get('name')} generato"


async def log(a: dict, run) -> str:
    text = str(a.get("text") or "")
    store.event("INFO", f"Automazione «{run.name}»: {text[:300]}", "automazioni")
    return text[:200]


async def flash_light(a: dict, run) -> str:
    entities = _list(a.get("entity"))
    if not entities:
        raise ActionError("nessuna entità luce specificata per il lampeggio")
    from agenti.home_assistant.home import brain
    if not brain.online:
        raise ActionError("Home Assistant non è collegato")
    count = max(1, min(10, int(a.get("count") or 3)))
    data = {}
    if a.get("color"):
        data["rgb_color"] = [int(a["color"].lstrip("#")[i:i+2], 16) for i in (0, 2, 4)] if len(a["color"].lstrip("#")) == 6 else [255, 255, 255]
    for _ in range(count):
        plan_on = {"calls": [{"domain": "light", "service": "turn_on", "entity_ids": entities, "data": {**data, "brightness_pct": 100}}]}
        await brain.execute(plan_on, f"lampeggio «{run.name}»", "automazione")
        await asyncio.sleep(0.5)
        plan_off = {"calls": [{"domain": "light", "service": "turn_off", "entity_ids": entities, "data": {}}]}
        await brain.execute(plan_off, f"spegnimento lampeggio «{run.name}»", "automazione")
        await asyncio.sleep(0.4)
    return f"lampeggio eseguito {count} volte su {', '.join(entities)}"


async def telegram(a: dict, run) -> str:
    text = str(a.get("text") or "")
    if not text:
        raise ActionError("testo messaggio telegram mancante")
    title = str(a.get("title") or run.name)
    from agenti.telegram.bot import bot
    msg = f"🔔 <b>{title}</b>\n{text}" if title else text
    await bot.notify(msg)
    return f"telegram inviato: {text[:80]}"


async def mission_watchdog(a: dict, run) -> str:
    pid = str(a.get("mission_id") or a.get("project_id") or "")
    if not pid:
        raise ActionError("mission_id obbligatorio per mission_watchdog")
    from agenti.agency import board
    from agenti.agency.client import AgencyRejected, AgencyUnavailable
    try:
        m = await board.focus(pid)
    except AgencyRejected as exc:
        raise ActionError(f"progetto «{pid}» non trovato") from exc
    except AgencyUnavailable as exc:
        raise ActionError("motore dei progetti non raggiungibile") from exc
    status_msg = (
        f"Avanzamento Progetto «{m['title']}»: {m['percent']}% ({m['counts']['done']}/{m['counts']['total']} task completati). "
        f"Stato: {m['status'].upper()}."
    )
    channels = a.get("channels") or ["telegram", "display"]
    done = []
    if "telegram" in channels:
        try:
            from agenti.telegram.bot import bot
            await bot.notify(f"🕵️ <b>Watchdog Progetto</b>\n{status_msg}")
            done.append("telegram")
        except Exception as exc:
            done.append(f"telegram err: {exc}")
    if "display" in channels:
        _desk().show("notice", {"icon": "🕵️", "title": f"Watchdog: {m['title']}", "text": status_msg}, key=f"auto:{run.id}:watchdog", ttl=180)
        done.append("display")
    if "email" in channels and a.get("to"):
        from agenti.agent.mailer import send
        done.append(await send(_list(a.get("to")), f"Watchdog: {m['title']}", status_msg, []))
    return "; ".join(done) or status_msg


async def deliver(a: dict, run) -> str:
    from agenti.tasks import commitments
    try:
        return commitments.deliver(str(a.get("task") or ""), run.vars, quiet=bus.states.quiet())
    except LookupError as exc:
        raise ActionError(str(exc))


LEAF = {"ha": ha, "speak": speak, "notify": notify, "widget": widget, "tv": tv, "holo": holo, "sound": sound, "agent": agent,
        "email": email, "http": http, "event": event, "log": log, "flash_light": flash_light, "telegram": telegram,
        "mission_watchdog": mission_watchdog, "deliver": deliver}
