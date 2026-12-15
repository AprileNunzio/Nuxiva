"""Runtime resolver for modular hearing algorithms selected from the 8080 Admin Anatomy page."""

from __future__ import annotations

import os

DEFAULT_STT_ALGO = "transcript_river_live"
DEFAULT_VAD_ALGO = "semantic_turn_addressee"

ALGORITHMS: tuple[str, ...] = (
    "transcript_river_live",
    "sherpa_onnx_streaming",
    "faster_whisper_batch",
    "speech_to_speech_live",
    "semantic_turn_addressee",
    "slm_context_arbiter",
    "silero_energy_vad",
)


def _selected_from_scanner(slot: str) -> str:
    try:
        from anatomy_scanner import scanner
        snap = scanner.scan()
        for entry in snap.get("slots") or ():
            if entry.get("slot") == slot:
                return str(entry.get("active_algorithm") or "").strip().lower()
    except Exception:
        return ""
    return ""


def active_stt_algorithm() -> str:
    override = os.environ.get("NUXIVA_EAR_STT_ALGO", "").strip().lower()
    if override:
        return override
    return _selected_from_scanner("senses.hearing.stt") or DEFAULT_STT_ALGO


def active_vad_algorithm() -> str:
    override = os.environ.get("NUXIVA_EAR_VAD_ALGO", "").strip().lower()
    if override:
        return override
    return _selected_from_scanner("senses.hearing.vad") or DEFAULT_VAD_ALGO
