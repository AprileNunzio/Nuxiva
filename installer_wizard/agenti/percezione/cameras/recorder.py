import asyncio
import collections
from pathlib import Path
import shutil
import subprocess
import time

from agenti.cameras import enroll, netguard, nvr_engine, secret_source
from agenti.cameras.cameras import CAM_DIR, cameras
from agenti.cameras.segments import SegmentError, strip_audio, video_args
from agenti.nvr.archive import archive
from state import store

SEGMENT_SECONDS = 60
STRIP_RETRIES = 3


def _source_args(cam: dict) -> list:
    if cam["kind"] == "webcam":
        dev = cam["url"] or "0"
        return ["-f", "v4l2", "-i", dev if dev.startswith("/dev/") else f"/dev/video{dev}"]
    return secret_source.input_args(cam["url"])


def _nvr_settings() -> dict:
    from agenti.nvr.service import nvr
    return nvr.settings


class Recorder:
    def __init__(self) -> None:
        self.procs: dict = {}
        self.audio: dict[str, dict] = {}
        self.failures: dict[str, int] = {}
        self.last_exit: dict[str, str] = {}
        self.backoff: dict[str, float] = {}
        self.backoff_delay: dict[str, float] = {}
        self.watchers: set = set()

    def _audio_ok(self, cam: dict) -> bool:
        return bool(self.audio.get(cam["id"], {}).get("allowed"))

    def _refresh_audio(self, wanted: dict) -> None:
        from agenti.nvr.notice import notice
        from agenti.nvr.privacy import camera_audio
        settings = _nvr_settings()
        rows = [camera_audio(c, settings) for c in wanted.values()]
        self.audio = {r["camera"]: r for r in rows}
        notice.tick(rows, settings)

    async def _start(self, cam: dict) -> None:
        if cam.get("kind") == "webcam":
            dev = str(cam.get("url") or "0")
            node_path = Path(dev if dev.startswith("/dev/") else f"/dev/video{dev}")
            if not node_path.exists():
                cid = cam["id"]
                self.backoff_delay[cid] = min(300, self.backoff_delay.get(cid, 15) * 2)
                self.backoff[cid] = time.time() + self.backoff_delay[cid]
                if self.last_exit.get(cid) != "device_not_found":
                    self.last_exit[cid] = "device_not_found"
                    store.event("WARN", f"Telecamera {cam['name']}: dispositivo {node_path} non trovato sul sistema (ENXIO)", "cameras")
                return
        incoming = CAM_DIR / cam["id"] / "incoming"
        incoming.mkdir(parents=True, exist_ok=True)
        args = ["ffmpeg", "-loglevel", "error", "-nostdin", *_source_args(cam),
                *video_args(cam), *(["-c:a", "aac"] if self._audio_ok(cam) else ["-an"]), "-f", "segment", "-segment_time", str(SEGMENT_SECONDS),
                "-reset_timestamps", "1", "-segment_format_options", "movflags=+faststart", "-strftime", "1", str(incoming / "seg_%Y%m%d_%H%M%S.mp4")]
        try:
            feed = None if cam["kind"] == "webcam" else secret_source.feed(cam["url"])
            proc = await asyncio.create_subprocess_exec(*args, stdout=asyncio.subprocess.DEVNULL, stderr=asyncio.subprocess.PIPE,
                                                        stdin=asyncio.subprocess.PIPE if feed else asyncio.subprocess.DEVNULL)
            if feed:
                proc.stdin.write(feed)
                await proc.stdin.drain()
                proc.stdin.close()
        except (OSError, ConnectionError) as exc:
            store.event("WARN", f"Telecamera {cam['name']}: avvio registrazione non riuscito ({netguard.redact(str(exc), cam['url'])})", "cameras")
            return
        self.procs[cam["id"]] = {"proc": proc, "sig": self._sig_of(cam)}
        task = asyncio.create_task(self._watch(cam, proc))
        self.watchers.add(task)
        task.add_done_callback(self.watchers.discard)
        mode = "audio+video" if self._audio_ok(cam) else "solo video"
        store.event("INFO", f"Registrazione cifrata avviata: {cam['name']} ({mode}, anello {cam['retention_min']} min)", "cameras")

    async def _watch(self, cam: dict, proc) -> None:
        tail: collections.deque = collections.deque(maxlen=4)
        while line := await proc.stderr.readline():
            text = line.decode("utf-8", "replace").strip()
            if text:
                tail.append(netguard.redact("".join(ch if ch.isprintable() else " " for ch in text), cam["url"])[:200])
        code = await proc.wait()
        if code in (0, -15, 255) and not tail:
            self.backoff.pop(cam["id"], None)
            self.backoff_delay.pop(cam["id"], None)
            return
        desc = ""
        if code == 240:
            desc = "dispositivo occupato da un altro programma (EBUSY)"
        elif code == 250:
            desc = "dispositivo non connesso o non trovato (ENXIO)"
        elif code == -15:
            desc = "arresto richiesto (SIGTERM)"

        reason = tail[-1] if tail else (desc or f"exit {code}")
        if desc and desc not in reason:
            reason = f"{reason} [{desc}]"

        cid = cam["id"]
        if code == 240:
            self.backoff_delay[cid] = 300
            self.backoff[cid] = time.time() + 300
        elif code not in (0, -15):
            self.backoff_delay[cid] = min(300, self.backoff_delay.get(cid, 15) * 2)
            self.backoff[cid] = time.time() + self.backoff_delay[cid]
        else:
            self.backoff.pop(cid, None)
            self.backoff_delay.pop(cid, None)

        if self.last_exit.get(cid) != reason:
            self.last_exit[cid] = reason
            store.event("WARN", f"Telecamera {cam['name']}: registrazione interrotta (recorder_exit {code}: {reason})", "cameras")

    def _stop(self, cid: str) -> None:
        rec = self.procs.pop(cid, None)
        if rec and rec["proc"].returncode is None:
            try:
                rec["proc"].terminate()
            except ProcessLookupError:
                pass

    @staticmethod
    def _sig(cam: dict) -> str:
        return f"{cam['kind']}|{cam['url']}|{cam['retention_min']}"

    def _sig_of(self, cam: dict) -> str:
        return f"{self._sig(cam)}|{int(self._audio_ok(cam))}"

    def _encrypt_pending(self, cam: dict) -> None:
        incoming = CAM_DIR / cam["id"] / "incoming"
        if not incoming.exists():
            return
        rec = self.procs.get(cam["id"])
        segments = sorted(incoming.glob("seg_*.mp4"))
        if rec and rec["proc"].returncode is None and segments:
            segments = segments[:-1]
        now = time.time()
        for seg in segments:
            try:
                if now - seg.stat().st_mtime >= 3:
                    self._archive_one(cam, seg)
            except SegmentError as exc:
                self._segment_failed(cam, seg, exc)
            except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as exc:
                store.event("WARN", f"Telecamera {cam['name']}: segmento non archiviato ({type(exc).__name__}: {exc})", "cameras")

    def _archive_one(self, cam: dict, seg) -> None:
        allowed = self._audio_ok(cam)
        if not allowed:
            strip_audio(seg)
        archive.ingest(cam["id"], seg, tier="continuous", audio_allowed=allowed)
        self.failures.pop(str(seg), None)

    def _segment_failed(self, cam: dict, seg, exc: SegmentError) -> None:
        key = str(seg)
        count = self.failures.get(key, 0) + 1
        self.failures[key] = count
        if exc.discard or count >= STRIP_RETRIES:
            seg.unlink(missing_ok=True)
            self.failures.pop(key, None)
            store.event("WARN", f"Telecamera {cam['name']}: segmento {seg.name} scartato ({exc})", "cameras")
        elif count == 1:
            store.event("WARN", f"Telecamera {cam['name']}: segmento {seg.name} non archiviato, nuovo tentativo ({exc})", "cameras")

    def _maintain(self, wanted: dict) -> None:
        if not archive.due():
            return
        from agenti.nvr.service import nvr
        events = nvr.store.camera_times(time.time() - int(nvr.settings.get("retention_days", 30)) * 86400)
        archive.maintain(events, nvr.settings, wanted)

    def _prune(self, cam: dict) -> None:
        folder = CAM_DIR / cam["id"]
        if not folder.exists():
            return
        cutoff = time.time() - cam["retention_min"] * 60 - SEGMENT_SECONDS
        for seg in folder.glob("seg_*.mp4"):
            try:
                if seg.stat().st_mtime < cutoff:
                    seg.unlink(missing_ok=True)
            except OSError:
                pass

    @staticmethod
    def _vision() -> tuple[list[dict], set[str]]:
        from agenti.vision.webcams import webcams
        selected = webcams.state.get("selected") or {}
        return list(webcams.state.get("devices") or []), {n for n in (selected.get("rgb"), selected.get("ir")) if n}

    def _enroll_connected_cameras(self, devices: list[dict], busy: set[str]) -> None:
        actions = enroll.plan(devices, cameras.items, busy)
        for cid in actions["remove"]:
            self._stop(cid)
            cameras.delete(cid)
            store.event("INFO", f"Telecamera doppia unita alla stessa webcam fisica: {cid}", "cameras")
        for cid, changes in actions["update"]:
            cameras.update(cid, changes)
        for body in actions["add"]:
            cameras.add(body)

    def _busy(self, cam: dict, busy: set[str]) -> bool:
        reason = enroll.busy_reason(cam, busy)
        if not reason:
            if self.last_exit.get(cam["id"]) == "in_use_by_vision":
                self.last_exit.pop(cam["id"], None)
            return False
        self._stop(cam["id"])
        if self.last_exit.get(cam["id"]) != reason:
            self.last_exit[cam["id"]] = reason
            store.event("INFO", f"Telecamera {cam['name']}: non registra perché la usa la visione di Nuxiva (stesso dispositivo)", "cameras")
        return True

    async def run(self) -> None:
        if not shutil.which("ffmpeg"):
            return
        while True:
            try:
                devices, busy = self._vision()
                self._enroll_connected_cameras(devices, busy)
                native = {r["camera"] for r in nvr_engine.camera_rows()} if nvr_engine.enabled() else set()
                wanted = {c["id"]: c for c in cameras.items.values() if cameras._recording(c) and c["id"] not in native and not self._busy(c, busy)}
                self._refresh_audio(wanted)
                for cid in list(self.procs):
                    rec = self.procs[cid]
                    if cid not in wanted or rec["sig"] != self._sig_of(wanted[cid]) or rec["proc"].returncode is not None:
                        self._stop(cid)
                now = time.time()
                for cid, cam in wanted.items():
                    if cid not in self.procs:
                        if now < self.backoff.get(cid, 0.0):
                            continue
                        await self._start(cam)
                    self._encrypt_pending(cam)
                    self._prune(cam)
                await asyncio.to_thread(self._maintain, wanted)
            except Exception as exc:
                store.event("WARN", f"Registratore telecamere: {exc}", "cameras")
            await asyncio.sleep(15)


recorder = Recorder()
