"""Speech-to-Speech Realtime adapter (Gemini Live / Deepgram / GPU full-duplex)."""

from __future__ import annotations

from typing import Any


def run(payload: dict[str, Any]) -> dict[str, Any]:
    text = str(payload.get("text") or "").strip()
    return {
        "algorithm": "speech_to_speech_live",
        "mode": "realtime_duplex",
        "text": text,
        "streaming": True,
        "zero_llm_tokens": False,
    }
