import asyncio
import json
import os
import re
import time
from pathlib import Path

from config import STATE_DIR, env_get
from sealed import write_private

TIMEOUT = 10.0
MISSION_ID = re.compile(r"^m[0-9a-f]{10}$")


class MissionUnavailable(Exception):
    pass


class MissionRefused(Exception):
    pass


def binary() -> str:
    return env_get("NUXIVA_MISSION_BIN", "/opt/nuxiva-native/bin/nuxiva-mission")


def root() -> Path:
    base = Path(env_get("NUXIVA_MISSION_DATA", "") or STATE_DIR / "missions")
    base.mkdir(parents=True, exist_ok=True, mode=0o700)
    return base


async def call(job: dict) -> dict:
    exe = binary()
    if not os.path.isabs(exe) or not os.access(exe, os.X_OK):
        raise MissionUnavailable("mission.binary_missing")
    process = await asyncio.create_subprocess_exec(
        exe, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL,
        env={"LANG": "C.UTF-8"}, close_fds=True)
    try:
        out, _ = await asyncio.wait_for(process.communicate(json.dumps(job).encode("utf-8")), TIMEOUT)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
        raise MissionUnavailable("mission.timeout")
    try:
        reply = json.loads(out[: 4 << 20])
    except (UnicodeDecodeError, json.JSONDecodeError):
        raise MissionUnavailable("mission.reply_malformed")
    if not isinstance(reply, dict) or process.returncode != 0 or reply.get("status") != "success":
        raise MissionRefused(str(reply.get("error", "mission.failed"))[:120] if isinstance(reply, dict) else "mission.failed")
    return reply


def now() -> int:
    return int(time.time())


def path(mission_id: str) -> Path:
    if not MISSION_ID.match(str(mission_id or "")):
        raise MissionRefused("mission.unknown")
    return root() / f"{mission_id}.json"


def save(mission_id: str, record: dict) -> None:
    write_private(path(mission_id), json.dumps(record, ensure_ascii=False).encode("utf-8"))


def load(mission_id: str) -> dict:
    target = path(mission_id)
    try:
        data = json.loads(target.read_text("utf-8"))
    except (OSError, json.JSONDecodeError):
        raise MissionRefused("mission.unknown")
    if not isinstance(data, dict) or not isinstance(data.get("ledger"), dict):
        raise MissionRefused("mission.unknown")
    return data


def listing() -> list[dict]:
    rows = []
    for item in sorted(root().glob("m*.json"), key=lambda p: p.stat().st_mtime, reverse=True)[:50]:
        try:
            rows.append(load(item.stem))
        except MissionRefused:
            continue
    return rows
