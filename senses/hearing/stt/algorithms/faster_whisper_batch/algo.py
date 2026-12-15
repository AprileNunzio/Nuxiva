"""Faster-Whisper Classic batch utterance transcription adapter."""

from __future__ import annotations

from typing import Any


def run(payload: dict[str, Any]) -> dict[str, Any]:
    text = str(payload.get("text") or "").strip()
    return {
        "algorithm": "faster_whisper_batch",
        "mode": "utterance_batch",
        "text": text,
        "streaming": False,
        "zero_llm_tokens": True,
    }
