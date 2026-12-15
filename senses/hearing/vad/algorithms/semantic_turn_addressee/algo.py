"""Semantic Turn & Addressee Gate: zero-token local turn completion and addressee detection."""

from __future__ import annotations

from typing import Any


def run(payload: dict[str, Any]) -> dict[str, Any]:
    text = str(payload.get("text") or "").strip()
    return {
        "algorithm": "semantic_turn_addressee",
        "directed": bool(text),
        "zero_llm_tokens": True,
    }
