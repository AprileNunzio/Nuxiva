import importlib.util
import logging
import threading
from typing import Callable

import numpy as np

from autonomy import cuda_paths
from autonomy.phantoms import is_phantom
from autonomy.sapi_stt import SapiRecognizer

log = logging.getLogger("nuxiva.localstt")
RATE = 16000
BEAM_SIZE = 5
NO_SPEECH_LIMIT = 0.6
LOGPROB_LIMIT = -1.0
HARD_LOGPROB_LIMIT = -1.4
COMPRESSION_LIMIT = 2.4
VAD = {"threshold": 0.55, "min_speech_duration_ms": 250, "min_silence_duration_ms": 600, "speech_pad_ms": 250}
GPU_ERRORS = (RuntimeError, ValueError, OSError)


def available() -> bool:
    return importlib.util.find_spec("faster_whisper") is not None


def keep_segment(segment) -> bool:
    no_speech = float(getattr(segment, "no_speech_prob", 0.0) or 0.0)
    logprob = float(getattr(segment, "avg_logprob", 0.0) or 0.0)
    ratio = float(getattr(segment, "compression_ratio", 0.0) or 0.0)
    if no_speech > NO_SPEECH_LIMIT and logprob < LOGPROB_LIMIT:
        return False
    return logprob >= HARD_LOGPROB_LIMIT and ratio <= COMPRESSION_LIMIT


class WhisperEngine:
    def __init__(self, model: str, folder: str, gpu: bool, language: str = "",
                 hotwords: Callable[[], list[str]] | None = None) -> None:
        self.model_name, self.folder, self.gpu = model, folder, gpu
        self.language = (language or "")[:2].lower()
        self.hotwords = hotwords
        self.model = None
        self.on_gpu = False
        self.lock = threading.Lock()

    def ready(self) -> bool:
        return available()

    def _build(self, device: str, compute: str):
        from faster_whisper import WhisperModel
        return WhisperModel(self.model_name, device=device, compute_type=compute, download_root=self.folder)

    def _load(self):
        if self.gpu:
            cuda_paths.register()
            try:
                model = self._build("cuda", "float16")
                self.on_gpu = True
                return model
            except GPU_ERRORS as exc:
                log.warning("GPU non utilizzabile per il riconoscimento (%s): uso la CPU", exc)
        self.on_gpu = False
        return self._build("cpu", "int8")

    def _options(self, lang: str | None) -> dict:
        options = {
            "language": (lang or self.language or None), "beam_size": BEAM_SIZE, "temperature": 0.0,
            "vad_filter": True, "vad_parameters": VAD, "condition_on_previous_text": False,
            "no_speech_threshold": NO_SPEECH_LIMIT, "log_prob_threshold": LOGPROB_LIMIT,
            "compression_ratio_threshold": COMPRESSION_LIMIT,
        }
        words = [w for w in (self.hotwords() if self.hotwords else []) if isinstance(w, str) and w.strip()]
        if words:
            options["hotwords"] = " ".join(words)
        return options

    def _run(self, audio: np.ndarray, lang: str | None) -> tuple[str, str]:
        segments, info = self.model.transcribe(audio, **self._options(lang))
        text = " ".join(s.text.strip() for s in segments if keep_segment(s)).strip()
        return text, str(getattr(info, "language", "") or "")

    def transcribe(self, pcm: bytes, lang: str | None = None) -> tuple[str, str]:
        audio = np.frombuffer(pcm, dtype=np.int16).astype(np.float32) / 32768.0
        with self.lock:
            if self.model is None:
                self.model = self._load()
            try:
                text, detected = self._run(audio, lang)
            except GPU_ERRORS as exc:
                if not self.on_gpu:
                    raise
                log.warning("Riconoscimento su GPU fallito (%s): passo alla CPU", exc)
                self.gpu, self.on_gpu = False, False
                self.model = self._build("cpu", "int8")
                text, detected = self._run(audio, lang)
        return ("" if is_phantom(text) else text), detected


def pick_engine(model: str, folder: str, gpu: bool, lang: str, hotwords: Callable[[], list[str]] | None = None):
    if available():
        return WhisperEngine(model, folder, gpu, lang, hotwords)
    return SapiRecognizer(lang)
