from __future__ import annotations

import asyncio
import logging
import shutil
from typing import Callable

import earconf
import live_sound

log = logging.getLogger("nuxiva.ear.playback_monitor")

SAMPLE_RATE = 16000
FRAME_BYTES = 960
RETRY_S = 5.0


def enabled() -> bool:
    return earconf.flag("NUXIVA_EAR_PLAYBACK_MONITOR", True)


def parse_default_sink(output: str) -> str:
    sink = output.strip().splitlines()[0].strip() if output.strip() else ""
    if not sink or sink.startswith("@"):
        return ""
    return sink if sink.endswith(".monitor") else f"{sink}.monitor"


async def discover_monitor(prefix: list[str]) -> str:
    if not shutil.which("pactl"):
        return ""
    try:
        proc = await asyncio.create_subprocess_exec(
            *prefix, "pactl", "get-default-sink",
            stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL,
        )
        out, _ = await asyncio.wait_for(proc.communicate(), timeout=2.0)
    except (OSError, asyncio.TimeoutError):
        return ""
    if proc.returncode != 0:
        return ""
    return parse_default_sink(out.decode("utf-8", errors="replace"))


def monitor_command(prefix: list[str], source: str, latency_ms: int = 30) -> list[str]:
    return [
        *prefix, "parec",
        f"--device={source}",
        "--format=s16le",
        f"--rate={SAMPLE_RATE}",
        "--channels=1",
        f"--latency-msec={max(10, min(200, int(latency_ms)))}",
    ]


class PlaybackMonitorCapture:
    def __init__(self, prefix_fn: Callable[[], list[str]], push_fn: Callable[[bytes], int] | None = None) -> None:
        self._prefix_fn = prefix_fn
        self._push = push_fn or live_sound.reference.push
        self._process: asyncio.subprocess.Process | None = None
        self.running = True
        self.source = ""

    async def run(self) -> None:
        while self.running:
            if not enabled() or not shutil.which("parec"):
                await asyncio.sleep(RETRY_S)
                continue
            prefix = self._prefix_fn()
            source = await discover_monitor(prefix)
            if not source:
                await asyncio.sleep(RETRY_S)
                continue
            self.source = source
            await self._stream(prefix, source)
            await asyncio.sleep(RETRY_S)

    async def _stream(self, prefix: list[str], source: str) -> None:
        cmd = monitor_command(prefix, source)
        try:
            proc = await asyncio.create_subprocess_exec(
                *cmd, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL,
            )
        except OSError as exc:
            log.debug("Avvio monitor riproduzione non riuscito: %s", exc)
            return
        self._process = proc
        try:
            assert proc.stdout is not None
            while self.running and proc.returncode is None:
                chunk = await proc.stdout.read(FRAME_BYTES * 2)
                if not chunk:
                    break
                self._push(chunk)
        except OSError as exc:
            log.debug("Lettura monitor riproduzione interrotta: %s", exc)
        finally:
            await self.stop_process()

    async def stop_process(self) -> None:
        proc, self._process = self._process, None
        if proc is not None and proc.returncode is None:
            try:
                proc.terminate()
                await asyncio.wait_for(proc.wait(), 1.0)
            except (ProcessLookupError, asyncio.TimeoutError):
                try:
                    proc.kill()
                except ProcessLookupError:
                    pass
