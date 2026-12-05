import asyncio
import logging
import os
import re
import sys
import time
from collections import deque
from pathlib import Path

import numpy as np
try:
    from faster_whisper import WhisperModel
    from faster_whisper.vad import VadOptions, get_speech_timestamps
except ImportError:
    WhisperModel = None
    VadOptions = None
    get_speech_timestamps = None

BACKEND = str(Path(__file__).resolve().parents[3] / "backend")
if BACKEND not in sys.path:
    sys.path.append(BACKEND)

import acoustic
import langpick
from learner import learner
from words import WordFixer
try:
    import vocabulary
except ImportError:
    try:
        from agenti.ear import vocabulary
    except ImportError:
        vocabulary = None

try:
    import online_stt
except ImportError:
    online_stt = None

log = logging.getLogger("nuxiva.ear")

RATE = 16000
MODEL_DIR = os.environ.get("NUXIVA_EAR_MODELS", "/opt/nuxiva-ear/models")
CPU = os.cpu_count() or 4
THREADS = max(2, min(8, CPU - 2))
HEAD_SECONDS = 1.8
MULTILANG = os.environ.get("NUXIVA_EAR_MULTILANG", "1").lower() not in ("0", "off", "no")
HOME_LANG = os.environ.get("NUXIVA_REPLY_LANG", "it").strip().lower()[:3] or "it"
LANGUAGES = langpick.allowed()
LANG_MIN_PROB = 0.75
LANG_MIN_SECONDS = 0.9
LID_FAST = os.environ.get("NUXIVA_EAR_LID_FAST", "1").lower() not in ("0", "off", "no")
PROMPTS = {"it": "Ehi, {name}, assistente digitale.", "en": "Hey {name}, digital assistant.", "es": "Oye, {name}, asistente digital.",
           "fr": "Hé, {name}, assistante numérique.", "de": "Hey {name}, digitale Assistentin.", "pt": "Ei, {name}, assistente digital."}


def _prompt(lang: str) -> str:
    from identity import assistant_name

    name = assistant_name()
    return PROMPTS.get(lang, "{name}.").format(name=name)


def _hotwords(lang: str) -> str:
    from identity import assistant_name

    if lang != HOME_LANG:
        return assistant_name()
    if vocabulary is not None:
        return vocabulary.hotwords_string(lang)
    return HOTWORDS["value"]
HALLUCINATIONS = {"", "grazie.", "grazie", "sottotitoli a cura di qtss", "sottotitoli creati dalla comunità amara.org",
                  "thank you.", "thanks for watching!", "you"}


def _has_avx2() -> bool:
    try:
        return "avx2" in open("/proc/cpuinfo", encoding="utf-8").read()
    except OSError:
        return True


AVX2 = _has_avx2()
MODEL_SIZE = os.environ.get("NUXIVA_STT_MODEL") or ("small" if CPU >= 6 and AVX2 else "base")
WAKE_MODEL = os.environ.get("NUXIVA_WAKE_MODEL") or ("base" if CPU >= 6 and AVX2 else "tiny")
SLOW_RTF = 0.8
BEAM = max(1, min(5, int(os.environ.get("NUXIVA_STT_BEAM") or (3 if CPU >= 8 and AVX2 else 1))))
WORD_CHECK = os.environ.get("NUXIVA_STT_WORDS", "1").lower() not in ("0", "off", "no")
FALLBACK = "base" if MODEL_SIZE not in ("base", "tiny") else "tiny"

started = time.time()
if WhisperModel is not None:
    model = WhisperModel(MODEL_SIZE, device="cpu", compute_type="int8", cpu_threads=THREADS, download_root=MODEL_DIR)
    wake_model = model if WAKE_MODEL == MODEL_SIZE else WhisperModel(
        WAKE_MODEL, device="cpu", compute_type="int8", cpu_threads=max(2, THREADS // 2), download_root=MODEL_DIR)
    VAD = VadOptions(threshold=0.5, min_speech_duration_ms=250, min_silence_duration_ms=300)
    log.info("Modelli pronti in %.1fs: comandi=%s, attivazione=%s (%d thread)",
             time.time() - started, MODEL_SIZE, WAKE_MODEL, THREADS)
else:
    model = None
    wake_model = None
    VAD = None
    log.info("faster-whisper non caricato: modalità locale pronta per esecuzione o fallback")

lock = asyncio.Lock()

HOTWORDS = {"value": learner.hotwords(), "at": time.time()}
SPEED: deque = deque(maxlen=6)
ACTIVE = {"model": model, "name": MODEL_SIZE}


def _terms() -> list[str]:
    if vocabulary is not None:
        return vocabulary.home_vocabulary_list(limit=200)
    return [w for w in str(HOTWORDS["value"] or "").split() if w]


FIXER = WordFixer(_terms)


def refresh_hotwords() -> None:
    if time.time() - HOTWORDS["at"] > 300:
        if vocabulary is not None:
            vocabulary.invalidate_cache()
            val = vocabulary.hotwords_string(HOME_LANG)
        else:
            val = learner.hotwords()
        HOTWORDS.update(value=val, at=time.time())


def has_speech(audio: np.ndarray) -> bool:
    return bool(get_speech_timestamps(audio, VAD))


def voiced_spans(audio: np.ndarray) -> list[tuple[float, float]]:
    if get_speech_timestamps is None or VAD is None:
        return []
    return acoustic.spans(get_speech_timestamps(audio, VAD))


def lid_model():
    if LID_FAST and wake_model is not None and WAKE_MODEL not in ("tiny", "tiny.en"):
        return wake_model
    return ACTIVE["model"]


def spoken_language(audio: np.ndarray) -> str:
    if not MULTILANG or len(audio) < RATE * LANG_MIN_SECONDS:
        return HOME_LANG
    try:
        lang, prob, ranked = lid_model().detect_language(audio)
    except (RuntimeError, ValueError) as exc:
        log.debug("Riconoscimento della lingua non disponibile: %s", exc)
        return HOME_LANG
    return langpick.pick(ranked or [(lang, prob)], HOME_LANG, LANGUAGES, LANG_MIN_PROB)


def _adapt(seconds: float, audio_seconds: float) -> None:
    if os.environ.get("NUXIVA_STT_MODEL") or ACTIVE["name"] == FALLBACK or audio_seconds < 1.0:
        return
    SPEED.append(seconds / audio_seconds)
    if len(SPEED) == SPEED.maxlen and sum(SPEED) / len(SPEED) > SLOW_RTF:
        log.warning("Trascrizione lenta su questo hardware (%.1fx il tempo reale): passo al modello %s",
                    sum(SPEED) / len(SPEED), FALLBACK)
        ACTIVE.update(model=wake_model if WAKE_MODEL == FALLBACK else WhisperModel(
            FALLBACK, device="cpu", compute_type="int8", cpu_threads=THREADS, download_root=MODEL_DIR), name=FALLBACK)


def transcribe(audio: np.ndarray, fast: bool = False, detect: bool = False, stages: dict | None = None) -> tuple[str, str]:
    started = time.time()
    lang = spoken_language(audio) if detect else HOME_LANG
    decoding = time.time()
    if stages is not None and detect:
        stages["lang_ms"] = int((decoding - started) * 1000)
    ear_mode = os.environ.get("NUXIVA_EAR_MODE", "offline").strip().lower()

    if not fast and ear_mode in ("online", "hybrid") and online_stt is not None:
        try:
            cloud_text = online_stt.transcribe_online(audio, lang, " ".join(p for p in (_prompt(lang), _hotwords(lang)) if p)[:600])
            if cloud_text:
                log.info("Trascrizione completata con successo tramite STT online (%s)", cloud_text)
                return cloud_text, lang
            if ear_mode == "online":
                log.warning("Trascrizione online non riuscita, fallback automatico sul motore offline")
        except Exception as exc:
            log.warning("Errore durante la chiamata STT online: %s, fallback locale", exc)

    if fast:
        segments, _ = wake_model.transcribe(audio, language=lang, beam_size=1, vad_filter=False,
                                            initial_prompt=_prompt(lang), condition_on_previous_text=False,
                                            hotwords=_hotwords(lang))
        return " ".join(s.text.strip() for s in segments).strip(), lang
    prompt = " ".join(p for p in (_prompt(lang), FIXER.prompt_tail()) if p)
    voiced = voiced_spans(audio)
    clip, offset = acoustic.trim(audio, voiced)
    segments, _ = ACTIVE["model"].transcribe(clip, language=lang, beam_size=BEAM, vad_filter=False,
                                             initial_prompt=prompt, condition_on_previous_text=False,
                                             hotwords=_hotwords(lang), word_timestamps=WORD_CHECK)
    grounded, unvoiced = acoustic.ground(list(segments), voiced, offset)
    if unvoiced:
        log.info("Parole senza voce sotto, scartate: %s", ", ".join(unvoiced))
    heard = FIXER.hear(grounded, prompt, HALLUCINATIONS)
    if heard.fixes:
        log.info("Parole corrette con il vocabolario di casa: %s",
                 ", ".join(f"{a} -> {b}" for a, b, _ in heard.fixes))
    if heard.dropped:
        log.info("Segmenti scartati: %s", ", ".join(f"{why}" for _, why in heard.dropped))
    FIXER.remember(heard.text)
    _adapt(time.time() - started, len(audio) / RATE)
    if stages is not None:
        stages["stt_ms"] = int((time.time() - decoding) * 1000)
        stages["confidence"] = round(float(heard.confidence), 3)
    return heard.text, lang


def live_transcribe(audio: np.ndarray, lang: str) -> str:
    if wake_model is None:
        return ""
    clip, _ = acoustic.trim(audio, voiced_spans(audio))
    segments, _ = wake_model.transcribe(clip, language=lang, beam_size=1, vad_filter=False,
                                        initial_prompt=_prompt(lang), condition_on_previous_text=False,
                                        hotwords=_hotwords(lang))
    text = " ".join(s.text.strip() for s in segments).strip()
    return "" if hallucination(text) else text


def head(audio: np.ndarray) -> np.ndarray:
    return audio[:int(RATE * HEAD_SECONDS)]


# Captions Whisper learned from subtitled videos and "hears" in silence or noise.
CREDITS = re.compile(r"\b(?:sottotitoli|sottotitolazione|subtitles|subtítulos|sous-titres)\b[^.!?]{0,40}"
                     r"(?:a cura|creati|revisione|by|por|par)[^.!?]*|amara\.org|\bqtss\b|thanks for watching"
                     r"|grazie (?:per la|della) visione|iscriviti al canale|subscribe to (?:the|my) channel", re.I)


def hallucination(text: str) -> bool:
    if text.lower().strip(" .") in HALLUCINATIONS:
        return True
    if not CREDITS.search(text):
        return False
    rest = re.findall(r"\w+", CREDITS.sub(" ", text))
    return len(rest) < 3


REVIEW_MODELS: dict = {}


def review_model(name: str):
    if name in ("", "same", ACTIVE["name"]):
        return ACTIVE["model"]
    if name not in REVIEW_MODELS:
        REVIEW_MODELS[name] = WhisperModel(name, device="cpu", compute_type="int8", cpu_threads=max(2, THREADS // 2),
                                           download_root=MODEL_DIR)
    return REVIEW_MODELS[name]


def transcribe_segments(audio: np.ndarray, name: str = "same", offset: float = 0.0) -> list[dict]:
    lang = spoken_language(audio)
    segments, _ = review_model(name).transcribe(audio, language=lang, beam_size=3, vad_filter=False,
                                                initial_prompt=_prompt(lang),
                                                condition_on_previous_text=False,
                                                hotwords=_hotwords(lang))
    return [{"start": round(offset + s.start, 2), "end": round(offset + s.end, 2), "text": s.text.strip()}
            for s in segments if s.text.strip() and not hallucination(s.text)]
