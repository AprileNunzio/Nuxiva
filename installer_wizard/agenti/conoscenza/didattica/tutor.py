import asyncio
import json
import os
import re
import tempfile
from datetime import date
from pathlib import Path

from config import STATE_DIR, env_get

from agenti.authz.principal import current

SLUG = re.compile(r"^[a-z0-9][a-z0-9_-]{0,63}$")
TIMEOUT = 15.0
MAX_REPLY = 32 << 20
MAX_DECK = 16 << 20
_locks: dict[str, asyncio.Lock] = {}


class TutorUnavailable(Exception):
    pass


class TutorRefused(Exception):
    pass


def binary() -> str:
    return env_get("NUXIVA_TUTOR_BIN", "/opt/nuxiva-native/bin/nuxiva-tutor")


def root() -> Path:
    base = Path(env_get("NUXIVA_TUTOR_DATA", "") or STATE_DIR / "tutor")
    base.mkdir(mode=0o700, parents=True, exist_ok=True)
    if base.is_symlink() or not base.is_dir():
        raise TutorUnavailable("tutor.storage_unsafe")
    return base


def learner() -> str:
    slug = (current.get().slug or "ospite").lower()
    return slug if SLUG.match(slug) else "ospite"


def today() -> int:
    return date.today().toordinal()


def _path(slug: str) -> Path:
    return root() / f"{slug}.json"


def load(slug: str) -> dict:
    path = _path(slug)
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    except FileNotFoundError:
        return {"retention": 0.9, "next_id": 0, "cards": []}
    with os.fdopen(fd, "rb") as handle:
        raw = handle.read(MAX_DECK + 1)
    if len(raw) > MAX_DECK:
        raise TutorRefused("tutor.deck_too_large")
    try:
        deck = json.loads(raw)
    except (UnicodeDecodeError, json.JSONDecodeError):
        raise TutorRefused("tutor.deck_corrupted")
    if not isinstance(deck, dict):
        raise TutorRefused("tutor.deck_corrupted")
    return deck


def save(slug: str, deck: dict) -> None:
    folder = root()
    fd, temp = tempfile.mkstemp(prefix=f".{slug}.", dir=folder)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(deck, handle, ensure_ascii=False, separators=(",", ":"))
            handle.flush()
            os.fsync(handle.fileno())
        os.chmod(temp, 0o600)
        os.replace(temp, folder / f"{slug}.json")
    except BaseException:
        Path(temp).unlink(missing_ok=True)
        raise


async def call(job: dict) -> dict:
    exe = binary()
    if not os.path.isabs(exe) or not os.access(exe, os.X_OK):
        raise TutorUnavailable("tutor.binary_missing")
    process = await asyncio.create_subprocess_exec(
        exe, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL,
        env={"LANG": "C.UTF-8"}, close_fds=True)
    try:
        out, _ = await asyncio.wait_for(process.communicate(json.dumps(job).encode("utf-8")), TIMEOUT)
    except asyncio.TimeoutError:
        process.kill()
        await process.wait()
        raise TutorUnavailable("tutor.timeout")
    if len(out) > MAX_REPLY:
        raise TutorRefused("tutor.reply_too_large")
    try:
        reply = json.loads(out)
    except (UnicodeDecodeError, json.JSONDecodeError):
        raise TutorUnavailable("tutor.reply_malformed")
    if not isinstance(reply, dict) or process.returncode != 0 or reply.get("status") != "success":
        raise TutorRefused(str((reply or {}).get("error", "tutor.failed"))[:120] if isinstance(reply, dict) else "tutor.failed")
    return reply


async def run(op: str, **fields) -> dict:
    slug = learner()
    lock = _locks.setdefault(slug, asyncio.Lock())
    async with lock:
        deck = load(slug)
        reply = await call({"op": op, "deck": deck, "today": today(), **fields})
        updated = reply.pop("deck", None)
        if isinstance(updated, dict):
            save(slug, updated)
        return reply


def parse_cards(topic: str, text: str) -> list[dict]:
    cards = []
    for line in str(text or "").splitlines():
        for sep in ("::", "|", "\t", " = "):
            if sep in line:
                front, back = line.split(sep, 1)
                if front.strip() and back.strip():
                    cards.append({"topic": topic.strip(), "front": front.strip(), "back": back.strip()})
                break
    return cards[:500]
