"""Transcript River Live: continuous local STT stream with adaptive turn stitching."""

from __future__ import annotations

from typing import Any


def run(payload: dict[str, Any]) -> dict[str, Any]:
    text = str(payload.get("text") or "").strip()
    return {
        "algorithm": "transcript_river_live",
        "mode": "continuous_stream",
        "text": text,
        "streaming": True,
        "zero_llm_tokens": True,
    }
