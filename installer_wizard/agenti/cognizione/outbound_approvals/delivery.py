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


def install() -> None:
    executors.register(Channel.TELEGRAM, deliver_telegram)
    executors.register(Channel.EMAIL, deliver_email)
