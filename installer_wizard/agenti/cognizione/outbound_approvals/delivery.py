import re
import tempfile
from pathlib import Path
from typing import Any, Dict

from server.features.outbound_approvals import executors
from server.features.outbound_approvals.models import Channel

CHAT = re.compile(r"^(@[A-Za-z0-9_]{5,64}|-?\d{1,20})$")
MAX_TEXT = 4000
MAX_OPTIONS = 10


def _missing(reason: str) -> Dict[str, Any]:
    return {"status": "not_configured", "performed": False, "reason": reason}


async def deliver_telegram(target: str, payload: Dict[str, Any]) -> Dict[str, Any]:
    from agenti.telegram.bot import bot

    if not bot.token:
        return _missing("telegram_not_configured")
    if not CHAT.match(target):
        return {"status": "error", "performed": False, "reason": "invalid_chat"}
    if payload.get("kind") == "poll":
        options = [str(o)[:100] for o in payload.get("options") or []][:MAX_OPTIONS]
        if len(options) < 2:
            return {"status": "error", "performed": False, "reason": "poll_needs_two_options"}
        await bot.call("sendPoll", chat_id=target, question=str(payload.get("question", ""))[:300],
                       options=[{"text": o} for o in options])
    else:
        text = str(payload.get("text", "")).strip()
        if not text:
            return {"status": "error", "performed": False, "reason": "empty_text"}
        await bot.call("sendMessage", chat_id=target, text=text[:MAX_TEXT])
    return {"status": "success", "performed": True, "channel": "telegram"}


async def deliver_email(target: str, payload: Dict[str, Any]) -> Dict[str, Any]:
    from agenti.agent.mailer import MailUnavailable, send

    invite = str(payload.get("ics", ""))
    if invite and not invite.startswith("BEGIN:VCALENDAR"):
        return {"status": "error", "performed": False, "reason": "invalid_invite"}
    with tempfile.TemporaryDirectory(prefix="nuxiva-mail-") as folder:
        files = []
        if invite:
            path = Path(folder) / "invito.ics"
            path.write_text(invite, encoding="utf-8")
            path.chmod(0o600)
            files.append(path)
        try:
            how = await send([target], str(payload.get("subject", ""))[:300], str(payload.get("body_text", "")), files)
        except MailUnavailable:
            return _missing("email_not_configured")
        except ValueError:
            return {"status": "error", "performed": False, "reason": "invalid_address"}
    return {"status": "success", "performed": True, "channel": "email", "via": how[:120]}


async def deliver_social(target: str, payload: Dict[str, Any]) -> Dict[str, Any]:
    import httpx

    from agenti.marketing import networks
    from agenti.research.safeweb import WebError

    posts = payload.get("posts")
    if not isinstance(posts, list) or not 1 <= len(posts) <= 25 or not all(isinstance(p, str) and 0 < len(p) <= MAX_TEXT for p in posts):
        return {"status": "error", "performed": False, "reason": "invalid_posts"}
    publisher = networks.PUBLISHERS.get(target)
    if publisher is None:
        return _missing(f"{target}_publishing_not_available")
    try:
        links = await publisher(posts)
    except networks.NotConfigured:
        return _missing(f"{target}_not_configured")
    except WebError:
        return {"status": "error", "performed": False, "reason": "instance_blocked"}
    except (httpx.HTTPError, KeyError, ValueError):
        return {"status": "error", "performed": False, "reason": f"{target}_rejected"}
    return {"status": "success", "performed": True, "channel": target, "links": links[:25]}


async def deliver_site(target: str, payload: Dict[str, Any]) -> Dict[str, Any]:
    import asyncio

    from agenti.outbound_approvals import publish

    try:
        done = await asyncio.to_thread(publish.run, payload)
    except publish.PublishError as exc:
        return {"status": "error", "performed": False, "reason": f"site_{exc}"}
    return {"status": "success", "performed": True, "channel": "site_publish", "target": target[:200], **done}


def install() -> None:
    executors.register(Channel.TELEGRAM, deliver_telegram)
    executors.register(Channel.EMAIL, deliver_email)
    executors.register(Channel.SOCIAL_POST, deliver_social)
    executors.register(Channel.SITE_PUBLISH, deliver_site)
