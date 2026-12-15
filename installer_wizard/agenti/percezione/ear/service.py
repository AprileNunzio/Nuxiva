import asyncio
from functools import partial
import logging
import os
import re
import secrets
import time

import numpy as np
import websockets

logging.basicConfig(level=logging.INFO, format="%(asctime)s [nuxiva.ear] %(levelname)s: %(message)s")
for noisy in ("websockets", "faster_whisper"):
    logging.getLogger(noisy).setLevel(logging.WARNING)

import addressee, av_fusion, capture, consensus, earconf, endpoint, enhance, feedback, live_sound, live_stream, stt
from attest_mixin import AttestMixin
from autolevel import AutoLevel
from barge_gate import observe as gate_observe
from broadcast import SESSIONS, broadcast_event, park_hidden, send_event
from danger import CONTROLS as RESCUE_CONTROLS, DangerEar, rescue_control
from defense_view import CONTROLS as DEFENSE_CONTROLS, defense_control
from display_connection import handle_display
from duplex_link import link as duplex_link
from enrollment import enroll_sample
from host_mic import HostMicCapture
from ingress import RealtimeInput
from keepalive import supervise
from learner import learner
from link_state import LINK, note_error, save_link
from livecap import LiveCaptions
from livegov import LiveGovernor
from music import MusicTap
from nvr_scribe import NvrScribe
from raw_dictation import transcribe_raw
from recorder import Recorder, write_chunk
from reviewer import Reviewer, activity
from scene import SoundScene
from speakers import SpeakerContext
from stopwatch import Stopwatch
from voiceprint import ENROLLED_AT, Voiceprints
from wakeword import WakeWord

log = logging.getLogger("nuxiva.ear")

RATE = 16000
PORT = int(os.environ.get("NUXIVA_EAR_PORT", "8093"))
FRAME = 480
PRE_ROLL = int(0.5 * RATE)
CONVERSATION_S = earconf.number("NUXIVA_EAR_CONVERSATION_S", 30.0, 5.0, 120.0)
MIN_UTTERANCE = 0.35
WAIT_FOR_SPEECH = 8.0
SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,40}$")
BARGE_IN = float(os.environ.get("NUXIVA_BARGE_IN", "0.7"))

voiceprints = Voiceprints()
speakers = SpeakerContext(voiceprints)
governor = LiveGovernor()
HOST_MIC: HostMicCapture | None = None


async def link_writer() -> None:
    while True:
        LINK["live"] = {**governor.status(), "continuous_stream": live_stream.enabled(), "addressee_filter": addressee.enabled()}
        LINK["host_mic"] = bool(HOST_MIC and HOST_MIC.is_capturing())
        save_link()
        await asyncio.sleep(5)


class Session(AttestMixin):

    def __init__(self, ws) -> None:
        self.ws = ws
        self.buffer = np.zeros(0, dtype=np.float32)
        self.ring = np.zeros(0, dtype=np.float32)
        self.noise = 0.004
        self.in_speech = False
        self.speech: list = []
        self.speech_start = 0.0
        self.endpoint = endpoint.make()
        self.channels = None
        self.mode = "idle"
        self.listen_until = 0.0
        self.conversation = False
        self.awaiting_command = False
        self.instant = False
        self.nuxiva_speaking = False
        self.echo_cancelled_input = False
        self.speech_during_playback = False
        self.last_level = 0.0
        self.waiting = 0
        self.raw: list | None = None
        self.alone: str | None = None
        self.bed_seen = 0.0
        self.voiceprints = voiceprints
        self.enroll: dict | None = None
        self.music = MusicTap()
        self.scene = SoundScene()
        self.danger = DangerEar()
        self.profile = enhance.NoiseProfile()
        self.wake = WakeWord()
        self.autolevel = AutoLevel()
        self.recorder = Recorder(secrets.token_hex(3))
        self.page: dict = {}
        self.opened = time.time()
        self.last_pcm_time = 0.0
        self.input = RealtimeInput(self._process_pcm, self._meter, self._reset_input)
        self.lang = stt.HOME_LANG
        self.live = LiveCaptions(self.broadcast, governor, stt.live_transcribe, self._identify_live, stt.lock)
        self.stream = live_stream.ContinuousStream(lambda: self.in_speech, self._deliver)

    async def send(self, **event) -> None:
        await send_event(self, **event)

    async def broadcast(self, **event) -> None:
        await broadcast_event(self, **event)

    async def set_mode(self, mode: str, seconds: float = WAIT_FOR_SPEECH, conversation: bool = False) -> None:
        self.mode = mode
        self.conversation = conversation and mode == "listening"
        self.listen_until = time.time() + seconds if mode == "listening" else 0.0
        await self.broadcast(type="state", state=mode, conversation=self.conversation)

    async def feed(self, pcm: bytes) -> None:
        if not self.page and time.time() - self.opened > 5 and any(s.page.get("visible") == "visible" for s in SESSIONS):
            log.info("Connessione senza identità chiusa: c'è una pagina visibile del display")
            await self.ws.close(4001, "pagina non identificata")
            return
        self.last_pcm_time = time.time()
        await self.input.feed(pcm, analyze=self.raw is None)
        if self.raw is not None:
            self.raw.append(pcm)

    async def _meter(self, rms):
        now = time.time()
        LINK["last_audio"], LINK["level"] = now, round(rms, 4)
        if now - self.last_level >= 0.1:
            self.last_level = now
            await self.broadcast(type="level", rms=round(min(1.0, rms * 12), 3), speech=self.in_speech,
                                 wake=round(self.wake.score, 2), analysis_dropped=self.input.dropped)

    async def _reset_input(self):
        self.wake.request_reset()
        self.scene.reset()
        self.buffer = np.zeros(0, dtype=np.float32)
        self.ring = np.zeros(0, dtype=np.float32)
        self.in_speech, self.speech = False, []
        self.endpoint.reset()
        self.stream.cancel()
        await self._drop_caption()

    async def _process_pcm(self, pcm):
        samples = np.frombuffer(pcm, dtype="<i2").astype(np.float32) / 32768.0
        self.buffer = np.concatenate([self.buffer, samples])
        while len(self.buffer) >= FRAME:
            frame, self.buffer = self.buffer[:FRAME], self.buffer[FRAME:]
            await self._frame(frame)
            await asyncio.sleep(0)

    async def _frame(self, frame: np.ndarray) -> None:
        now = time.time()
        frame = enhance.stream_frame(raw_frame := frame, self.mode == "listening" or self.noise > 0.015)
        rms = float(np.sqrt(np.mean(frame * frame)) + 1e-9)
        leveled = self.autolevel.apply(frame, rms, self.noise)
        advice = self.autolevel.take_advice()
        if advice:
            LINK["mic_level"] = advice
            await self.send(type="mic_level", advice=advice)
        heard = self.scene.hear(frame, rms, self.noise, self.music.playing)
        if heard.music:
            self.bed_seen = now
        await live_sound.frame_events(self, raw_frame, frame, heard.music or self.music.playing, now)
        self.music.feed(frame, rms, self.noise, self.mode == "idle" and not self.nuxiva_speaking, now,
                        heard.music if self.scene.native else None)
        voiced = heard.voiced
        await gate_observe(self, frame, voiced, heard.music or self.music.playing)
        if voiced:
            activity.voice()
        chunk = self.recorder.feed(frame, rms, voiced or self.in_speech, self.noise, now,
                                   self.nuxiva_speaking or self.enroll is not None or heard.music,
                                   self.profile.magnitude)
        if chunk is not None:
            asyncio.create_task(self._save(chunk))
        if self.nuxiva_speaking and not self.echo_cancelled_input:
            self.in_speech, self.speech = False, []
            self.stream.cancel()
            await self._drop_caption()
            if self.enroll is None and await self.wake.detect(frame) and self.wake.score >= BARGE_IN:
                self.nuxiva_speaking = False
                await self.broadcast(type="barge")
                await self._instant_wake()
            return
        if not self.nuxiva_speaking and self.mode == "idle" and self.enroll is None and await self.wake.detect(leveled):
            await self._instant_wake()
        if self.mode == "listening" and now > self.listen_until:
            if self.in_speech or self.stream.has_pending:
                self.listen_until = now + 4.0
            else:
                await self._listen_timeout()

        if not self.in_speech:
            if not voiced:
                self.noise = self.noise * 0.97 + rms * 0.03
                self.profile.learn(frame)
                self.stream.on_silence_tick()
            self.ring = np.concatenate([self.ring, frame])[-PRE_ROLL:]
            if voiced:
                self.stream.on_speech_activity()
                self.in_speech, self.speech_start = True, now
                self.endpoint.begin(now)
                self.speech = [self.ring.copy()]
                self.speech_during_playback = self.nuxiva_speaking
                self.live.begin(self._addressed() and not self.speech_during_playback)
            return

        self.speech.append(frame)
        self.live.tick(self.speech, self.lang, self._addressed(), voiced)
        duration = now - self.speech_start
        reason = self.endpoint.frame(now, voiced)
        if reason is not None:
            audio = np.concatenate(self.speech)
            keep_tail = audio[-int(0.15 * RATE):] if live_stream.enabled() else np.zeros(0, dtype=np.float32)
            tail = audio[-PRE_ROLL:] if reason != "too_long" else keep_tail
            self.in_speech, self.speech, self.ring = False, [], tail.copy()
            instant, self.instant = self.instant, False
            caption = self.live.end()
            if duration >= MIN_UTTERANCE:
                overlap = self.speech_during_playback
                attentive = (self.mode == "listening" or instant or self.stream.has_pending) and not overlap
                asyncio.create_task(self._utterance(audio, attentive, self.conversation and not overlap,
                                                    instant and not overlap, caption, overlap=overlap,
                                                    forced_split=reason == "too_long"))
            elif caption["utt"]:
                await self.broadcast(type="caption_drop", utt=caption["utt"])

    async def _save(self, chunk) -> None:
        try:
            await asyncio.to_thread(write_chunk, chunk)
        except OSError as exc:
            note_error("salvataggio della registrazione", exc)

    def _addressed(self) -> bool:
        return self.mode == "listening" or self.instant or self.stream.has_pending

    async def _drop_caption(self) -> None:
        caption = self.live.end()
        if caption["utt"]:
            await self.broadcast(type="caption_drop", utt=caption["utt"])

    async def _listen_timeout(self) -> None:
        if self.in_speech:
            self.in_speech, self.speech, self.ring = False, [], np.zeros(0, dtype=np.float32)
            self.endpoint.reset()
            await self._drop_caption()
        if self.awaiting_command:
            self.awaiting_command = False
            learner.on_false_wake(), self.recorder.note("false_wake")
        if self.conversation:
            await self.broadcast(type="conversation_end")
        await self.set_mode("idle")

    async def _instant_wake(self) -> None:
        if not await asyncio.to_thread(self.wake.judge, voiceprints, earconf.flag("NUXIVA_VOICEPRINT_ENFORCE", False)):
            return
        self.instant = self.awaiting_command = True
        learner.on_wake(None, 0)
        self.recorder.note("wake", source="instant", score=round(self.wake.score, 2))
        self.endpoint.wake()
        await self.broadcast(type="wake", source="instant", mid_speech=self.in_speech)
        await self.set_mode("listening")

    async def _utterance(self, audio: np.ndarray, attentive: bool, followup: bool, instant: bool, caption: dict,
                         overlap: bool = False, forced_split: bool = False) -> None:
        self.recorder.hold(20)
        watch = Stopwatch()
        if not await asyncio.to_thread(stt.has_speech, audio):
            await self.broadcast(type="caption_drop", utt=caption["utt"])
            if instant and not self.in_speech and not self.stream.has_pending:
                await self._wake_only()
            elif attentive and self.mode == "listening" and time.time() > self.listen_until and not self.stream.has_pending:
                await self.set_mode("idle")
            return
        watch.lap("vad")
        clean, probe_audio, _ = await asyncio.to_thread(enhance.clean_pair, audio, self.profile, self.noise)
        watch.lap("clean")
        if self.enroll is not None:
            await self.broadcast(type="caption_drop", utt=caption["utt"])
            await enroll_sample(self, voiceprints, clean, audio)
            return
        attentive = attentive or self.stream.has_pending
        if not attentive and self.waiting >= 2:
            await self.broadcast(type="caption_drop", utt=caption["utt"])
            return
        self.waiting += 0 if attentive else 1
        woke, overheard, probe = instant, None, ""
        try:
            async with stt.lock:
                t = time.time()
                if not attentive:
                    stt.refresh_hotwords()
                    probe, _ = await asyncio.to_thread(stt.transcribe, stt.head(clean), True, False)
                    if not learner.find_wake(probe):
                        learner.on_miss(probe)
                        self.recorder.note("heard", text=probe)
                        overheard = await self._overheard(clean, probe, caption)
                if overheard is None:
                    if attentive:
                        await self.broadcast(type="state", state="transcribing", conversation=followup)
                    text, lang = await asyncio.to_thread(stt.transcribe, clean, False, True, watch.stages)
                    text = await consensus.agree(self.channels, clean, text, lang, watch.stages)
                    if not attentive:
                        confirmed = learner.find_wake(text)
                        if confirmed is None or confirmed[0] >= 3 or stt.hallucination(text):
                            self.recorder.note("heard", text=text or probe)
                            overheard = text or caption["text"] or probe
                        else:
                            woke = True
                            if overlap and self.nuxiva_speaking:
                                await self.broadcast(type="barge")
                            self.recorder.note("wake", source="speech")
                            await self.broadcast(type="wake", source="speech")
                    ms = int((time.time() - t) * 1000)
        finally:
            self.waiting -= 0 if attentive else 1
        if overheard is not None:
            await self._heard(overheard, probe_audio, caption)
            return
        if live_stream.enabled():
            await self.stream.push(text, lang, ms, clean, woke, followup, caption, watch.summary(), probe_audio, forced_split=forced_split)
            return
        await self._deliver(text, lang, ms, clean, woke, followup, caption, watch.summary(), probe_audio)

    async def _overheard(self, clean: np.ndarray, probe: str, caption: dict) -> str:
        if capture.journal_on() and capture.full_text_on() and len(clean) > len(stt.head(clean)) and governor.background_ok():
            full, _ = await asyncio.to_thread(stt.transcribe, clean, True, False)
            if full and not stt.hallucination(full):
                return full
        return caption["text"] or probe

    async def _heard(self, text: str, clean: np.ndarray, caption: dict) -> None:
        if not text.strip():
            await self.broadcast(type="caption_drop", utt=caption["utt"])
            return
        proof = await asyncio.to_thread(self._attest, clean)
        slug, score = proof["slug"], proof["score"]
        await self._danger_words(text, slug)
        if not proof["verified"] and self._programme():
            await self.broadcast(type="caption_drop", utt=caption["utt"])
            return
        await self.broadcast(type="heard", text=text, utt=caption["utt"], speaker=slug, speaker_score=round(score, 3),
                             voice_known=self._known(slug), verified=bool(proof["verified"]))
        asyncio.create_task(capture.store(note_error, "heard", text, self.lang, slug, score, False, 0, caption, clean))

    async def _deliver(self, text: str, lang: str, ms: int, clean: np.ndarray, woke: bool, followup: bool,
                       caption: dict, stages: dict, probe_audio: np.ndarray | None = None) -> None:
        self.lang = lang
        found = learner.find_wake(text)
        command = text[found[1]:].strip(" ,.!?") if found and found[0] < 3 else text.strip()
        log.info("Sentito (%d ms, fasi=%s, attivazione=%s, conversazione=%s): %s", ms, stages, woke, followup, text)
        if woke and found:
            learner.on_wake(found[2], ms)
        if not stt.hallucination(command):
            await self._danger_words(command, self.alone)
        if stt.hallucination(command) or len(command) <= 2:
            await self.broadcast(type="caption_drop", utt=caption["utt"])
            if (woke or self.awaiting_command) and not self.in_speech and not self.stream.has_pending:
                await self._wake_only()
            elif not self.in_speech and not self.stream.has_pending:
                await self.set_mode("idle")
            return
        expected, self.awaiting_command = self.awaiting_command, False
        speaker, score, turn, dominant = await asyncio.to_thread(speakers.inspect_dual, clean, probe_audio, self.alone, self._programme())
        verdict = addressee.evaluate(text, woke=woke, followup=followup and not woke and not expected, expected=expected,
                                     turn=turn, alone=self.alone, visual=av_fusion.visual_store.current())
        if not verdict.directed:
            log.info("Parlato rivolto ad altri (%s, score=%.2f): ignorato", verdict.reason, verdict.score)
            await self._heard(text, probe_audio if probe_audio is not None else clean, caption)
            return
        learner.on_command()
        self.recorder.note("transcript", text=command, dur=round(len(clean) / RATE, 2), woke=woke, ms=ms, stages=stages)
        command, _ = __import__("idiolect").apply_and_learn(speaker, bool(turn.get("voice_verified")), command, len(clean) / RATE, lang)
        if turn.get("mixed_speakers"):
            async with stt.lock:
                verified, _ = await asyncio.to_thread(stt.transcribe, dominant, False, True)
            wake = learner.find_wake(verified)
            if wake and wake[0] < 3:
                verified = verified[wake[1]:]
            if re.findall(r"\w+", command.casefold()) != re.findall(r"\w+", verified.casefold()):
                await self.broadcast(type="caption_drop", utt=caption["utt"])
                await self.set_mode("idle")
                return
        if self._programme() and voiceprints.ready and voiceprints.samples and not speaker:
            log.info("Parlato non verificato durante musica o programma (%s): ignorato", turn.get("voice_reason"))
            await self.broadcast(type="caption_drop", utt=caption["utt"])
            await self.set_mode("idle")
            return
        voice_ref = capture.spool(note_error, "command", command, lang, speaker, score, woke, ms, caption, clean)
        if earconf.flag("NUXIVA_VOICEPRINT_ENFORCE", False) and voiceprints.ready and len(voiceprints.samples) > 0 and not speaker:
            log.info("Voce non riconosciuta tra i profili registrati (score=%.2f): comando ignorato per sicurezza", score)
            await self.broadcast(type="caption_drop", utt=caption["utt"])
            await self.set_mode("idle")
            return
        await self.broadcast(**(turn | {"type": "transcript", "text": command, "ms": ms, "lang": lang, "stages": stages,
                                        "followup": followup and not woke and not expected, "speaker": speaker,
                                        "speaker_score": round(score, 3), "voice_known": self._known(speaker),
                                        "utt": caption["utt"], "voice_ref": voice_ref}))
        auto_followup = earconf.number("NUXIVA_EAR_AUTO_FOLLOWUP", 8.0, 0.0, 30.0)
        await self.set_mode("listening", seconds=auto_followup, conversation=True) if auto_followup > 0.0 else await self.set_mode("idle")

    async def _danger_words(self, text: str, speaker: str | None) -> None:
        verdict = self.danger.text(text, self.music.playing)
        if verdict is not None:
            await self.broadcast(type="danger", source="words", speaker=speaker, **verdict)

    @staticmethod
    def _known(slug: str | None) -> bool | None:
        return voiceprints.count(slug) >= ENROLLED_AT if slug and voiceprints.ready else None

    async def _wake_only(self) -> None:
        self.awaiting_command = True
        await self.broadcast(type="wake_only")
        await self.set_mode("listening")

    async def control(self, msg: dict) -> None:
        kind = msg.get("type")
        if await duplex_link.handle(self, kind, msg):
            return
        if kind == "listen":
            learner.on_manual_listen()
            await self.set_mode("listening")
        elif kind == "followup":
            seconds = max(3.0, min(120.0, float(msg.get("seconds", 8))))
            if msg.get("conversation"):
                seconds = max(seconds, CONVERSATION_S)
            await self.set_mode("listening", seconds, conversation=bool(msg.get("conversation")))
        elif kind == "speaking":
            self.nuxiva_speaking = bool(msg.get("on"))
            self.echo_cancelled_input = self.nuxiva_speaking and msg.get("echo_cancelled") is True and earconf.flag("NUXIVA_EAR_DUPLEX", False)
            if self.nuxiva_speaking:
                self.wake.request_reset()
        elif kind in RESCUE_CONTROLS:
            await rescue_control(kind, msg, SESSIONS, self.broadcast)
        elif kind in DEFENSE_CONTROLS:
            await defense_control(kind, msg, self.broadcast)
        elif kind == "mic_adjusted":
            self.autolevel.rejudge()
        elif kind == "presence":
            alone = str(msg.get("alone") or "")
            self.alone = alone if SLUG_RE.match(alone) else None
        elif kind == "enroll_start":
            slug = str(msg.get("slug") or "")
            if SLUG_RE.match(slug) and (voiceprints.ready or msg.get("train")):
                count = voiceprints.count(slug) if voiceprints.ready else 0
                self.enroll = {"slug": slug, "count": count, "train": bool(msg.get("train")), "expect": ""}
                stt.HOTWORDS["at"] = 0.0
                await self.send(type="enroll_progress", count=self.enroll["count"], ok=True)
            else:
                await self.send(type="enroll_unavailable")
        elif kind == "enroll_expect" and self.enroll is not None:
            expect = str(msg.get("kind") or "")
            self.enroll["expect"] = expect if expect in ("wake", "command", "reading") else ""
        elif kind == "enroll_stop":
            done, self.enroll = self.enroll, None
            await self.send(type="enroll_done", count=(done or {}).get("count", 0))
        elif kind == "transcribe_start":
            self.input.clear()
            self.raw = []
        elif kind == "transcribe_end":
            await transcribe_raw(self)
        elif kind == "stats":
            await self.send(type="stats", **learner.summary(), instant=self.wake.ready, voiceprint=voiceprints.ready, duplex=duplex_link.health())
        elif kind == "client":
            self.page = {"page": str(msg.get("page") or "")[:12], "visible": str(msg.get("visible") or "")[:10],
                         "href": str(msg.get("href") or self.page.get("href", ""))[:60], "since": self.page.get("since", time.time())}
            LINK["pages"] = [s.page for s in SESSIONS if s.page]
            await park_hidden()
        elif kind == "cancel":
            self.in_speech, self.speech = False, []
            self.endpoint.reset()
            self.stream.cancel()
            await self._drop_caption()
            await self.set_mode("idle")


async def main() -> None:
    global HOST_MIC
    reviewer = Reviewer(lambda: any(s.mode != "idle" or s.in_speech or s.nuxiva_speaking for s in SESSIONS))
    HOST_MIC = host_mic = HostMicCapture(Session)
    handler = partial(handle_display, make_session=Session, voiceprints=voiceprints, host_mic=host_mic)
    async with websockets.serve(handler, "127.0.0.1", PORT, max_size=2 ** 20, ping_interval=20, ping_timeout=90):
        await asyncio.gather(supervise("stato", link_writer), supervise("revisione", reviewer.run),
                             supervise("registro", capture.maintenance), supervise("feedback", lambda: feedback.run(voiceprints)),
                             supervise("microfono del computer", host_mic.run),
                             supervise("trascrizione registrazioni", NvrScribe(voiceprints, lambda: any(
                                 s.mode != "idle" or s.in_speech or s.nuxiva_speaking for s in SESSIONS)).run))


if __name__ == "__main__":
    asyncio.run(main())
