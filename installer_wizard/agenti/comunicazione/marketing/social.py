import asyncio
import json
import os

from config import env_get

TIMEOUT = 10.0
PLATFORMS = ("x", "bluesky", "mastodon", "threads", "linkedin", "instagram", "facebook", "telegram")


class SocialUnavailable(Exception):
    pass


class SocialRefused(Exception):
    pass


def binary() -> str:
    return env_get("NUXIVA_SOCIAL_BIN", "/opt/nuxiva-native/bin/nuxiva-social")


async def call(job: dict) -> dict:
    exe = binary()
    if not os.path.isabs(exe) or not os.access(exe, os.X_OK):
        raise SocialUnavailable("social.binary_missing")
    process = await asyncio.create_subprocess_exec(
        exe, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL,
        env={"LANG": "C.UTF-8"}, close_fds=True)
    try:
        out, _ = await asyncio.wait_for(process.communicate(json.dumps(job).encode("utf-8")), TIMEOUT)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
        raise SocialUnavailable("social.timeout")
    try:
        reply = json.loads(out[: 4 << 20])
    except (UnicodeDecodeError, json.JSONDecodeError):
        raise SocialUnavailable("social.reply_malformed")
    if not isinstance(reply, dict) or process.returncode != 0 or reply.get("status") != "success":
        raise SocialRefused(str(reply.get("error", "social.failed"))[:120] if isinstance(reply, dict) else "social.failed")
    return reply


def platforms(text: str) -> list[str]:
    names = [p.strip().lower() for p in str(text or "").replace(";", ",").split(",") if p.strip()]
    aliases = {"twitter": "x", "bsky": "bluesky", "fb": "facebook", "ig": "instagram", "in": "linkedin"}
    return list(dict.fromkeys(aliases.get(n, n) for n in names if aliases.get(n, n) in PLATFORMS))


def tags(text: str) -> list[str]:
    return [t.strip() for t in str(text or "").replace(";", ",").split(",") if t.strip()][:30]
