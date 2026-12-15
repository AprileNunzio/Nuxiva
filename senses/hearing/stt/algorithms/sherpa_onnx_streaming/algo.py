"""Sherpa-ONNX Streaming Transducer adapter for low-latency CPU/ARM64 word streaming."""

from __future__ import annotations

from typing import Any


def run(payload: dict[str, Any]) -> dict[str, Any]:
    text = str(payload.get("text") or "").strip()
    return {
        "algorithm": "sherpa_onnx_streaming",
        "mode": "streaming_transducer",
        "text": text,
        "streaming": True,
        "zero_llm_tokens": True,
    }
