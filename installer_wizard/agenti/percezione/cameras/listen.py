import array
import asyncio
import logging
import shutil
import time

from agenti.cameras import detect, events, live, options
from agenti.cameras.cameras import cameras

log = logging.getLogger("nuxiva.cameras")
RATE = 8000
SECONDS = 4
EVERY = 20.0
COOLDOWN = 120.0
LAST: dict[str, float] = {}


def allowed(row: dict) -> bool:
    if row["kind"] != "ip":
        return False
    cam = cameras.items.get(row["id"][2:]) or {}
    try:
        from agenti.nvr.privacy import camera_audio
        from agenti.nvr.service import nvr
        return bool(camera_audio(cam, nvr.settings).get("allowed"))
    except (ImportError, AttributeError, KeyError, ValueError):
        return False


def pcm(raw: bytes) -> list[float]:
    usable = len(raw) - len(raw) % 2
    samples = array.array("h")
    samples.frombytes(raw[:usable])
    return [s / 32768.0 for s in samples]


async def capture(row: dict) -> list[float]:
    exe = shutil.which("ffmpeg")
    if not exe:
        return []
    args = [exe, "-nostdin", "-loglevel", "error", *live.ffmpeg_input(row), "-vn", "-t", str(SECONDS),
            "-ac", "1", "-ar", str(RATE), "-f", "s16le", "pipe:1"]
    feed = live.ffmpeg_feed(row)
    proc = await asyncio.create_subprocess_exec(*args, stdin=asyncio.subprocess.PIPE if feed else asyncio.subprocess.DEVNULL,
                                                stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL)
    try:
        out, _ = await asyncio.wait_for(proc.communicate(feed), timeout=SECONDS + 12)
    except asyncio.TimeoutError:
        proc.kill()
        await proc.wait()
        return []
    return pcm(out)


async def check(row: dict) -> bool:
    samples = await capture(row)
    if len(samples) < RATE * 2:
        return False
    found = await asyncio.to_thread(detect.cry, samples, RATE)
    if not found or time.time() - LAST.get(row["id"], 0) < COOLDOWN:
        return False
    LAST[row["id"]] = time.time()
    events.add("cry", row["id"], row["name"], f"Pianto rilevato: {row['name']}")
    return True


async def tick() -> int:
    saved = options.read()
    rows = [r for r in live.listing() if (saved.get(r["id"]) or options.DEFAULTS).get("listen") and allowed(r)]
    for row in rows:
        try:
            await check(row)
        except (OSError, ValueError):
            log.warning("Ascolto non riuscito: %s", row["name"])
    return len(rows)


async def run() -> None:
    while True:
        if detect.available():
            await tick()
        await asyncio.sleep(EVERY)
