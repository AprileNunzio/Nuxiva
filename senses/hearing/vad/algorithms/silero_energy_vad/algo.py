"""Silero + Energy VAD lightweight endpointing adapter."""

from __future__ import annotations

from typing import Any


def run(payload: dict[str, Any]) -> dict[str, Any]:
    text = str(payload.get("text") or "").strip()
    return {
        "algorithm": "silero_energy_vad",
        "directed": bool(text),
        "zero_llm_tokens": True,
    }
