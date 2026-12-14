from __future__ import annotations

import math
from typing import Any

import numpy as np

import idiolect
import native_core

SCRIPTS: dict[str, dict[str, list[str]]] = {
    "it": {
        "words": ["Nuxiva", "luce", "cucina", "musica", "temperatura"],
        "phrases": [
            "Ehi Nuxiva, accendi la luce in cucina e dimmi che ore sono.",
            "Nuxiva, imposta la temperatura in salotto e metti la mia musica.",
        ],
    },
    "en": {
        "words": ["Nuxiva", "light", "kitchen", "music", "temperature"],
        "phrases": [
            "Hey Nuxiva, turn on the kitchen light and tell me the time.",
            "Nuxiva, set the living room temperature and play my music.",
        ],
    },
    "es": {
        "words": ["Nuxiva", "luz", "cocina", "música", "temperatura"],
        "phrases": [
            "Oye Nuxiva, enciende la luz de la cocina y dime qué hora es.",
            "Nuxiva, ajusta la temperatura del salón y pon mi música.",
        ],
    },
    "fr": {
        "words": ["Nuxiva", "lumière", "cuisine", "musique", "température"],
        "phrases": [
            "Hé Nuxiva, allume la lumière de la cuisine et dis-moi l'heure.",
            "Nuxiva, règle la température du salon et lance ma musique.",
        ],
    },
}


def resolve_lang(raw: str | None) -> str:
    code = str(raw or "it").strip().lower()[:2]
    return code if code in SCRIPTS else "it"


def build_guided_plan(lang: str | None = "it", assistant_name: str = "Nuxiva") -> list[dict[str, Any]]:
    code = resolve_lang(lang)
    name = (assistant_name or "Nuxiva").strip()[:32] or "Nuxiva"
    spec = SCRIPTS[code]
    steps: list[dict[str, Any]] = []
    idx = 0
    for word in spec["words"]:
        text = name if word == "Nuxiva" else word
        steps.append({"index": idx, "kind": "word", "text": text, "lang": code})
        idx += 1
    for phrase in spec["phrases"]:
        text = phrase.replace("Nuxiva", name)
        steps.append({"index": idx, "kind": "phrase", "text": text, "lang": code})
        idx += 1
    return steps


def _levenshtein_sim(a: str, b: str) -> float:
    if a == b:
        return 1.0
    m, n = len(a), len(b)
    mx = max(m, n)
    if mx == 0:
        return 1.0
    prev = list(range(n + 1))
    for i, ca in enumerate(a, 1):
        curr = [i] + [0] * n
        for j, cb in enumerate(b, 1):
            curr[j] = min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + (ca != cb))
        prev = curr
    return max(0.0, min(1.0, 1.0 - prev[n] / float(mx)))


def evaluate_step(expected: str, heard: str, raw_audio: np.ndarray | None = None, noise_floor: float = 0.004) -> dict[str, Any]:
    if raw_audio is not None and len(raw_audio) > 0:
        native_fn = native_core.symbol("ear_score_enrollment_step")
        if native_fn is not None:
            res = native_fn(str(expected), str(heard), np.asarray(raw_audio, dtype="<f4").tobytes(), float(noise_floor))
            return {
                "passed": bool(res["passed"]),
                "similarity": round(float(res["similarity"]), 3),
                "snr_db": round(float(res["snr_db"]), 1),
                "clip_ratio": round(float(res["clip_ratio"]), 4),
                "reason": str(res["reason"]),
                "learned_pairs": [(str(a), str(b)) for a, b in res["learned_pairs"]],
            }
        arr = np.asarray(raw_audio, dtype=np.float32)
        rms = float(np.sqrt(np.mean(arr * arr)))
        snr_db = 20.0 * math.log10(max(rms, 1e-6) / max(noise_floor, 1e-5))
        clip_ratio = float(np.mean(np.abs(arr) >= 0.985))
        if arr.size < 3200 or rms < 0.002:
            return {"passed": False, "similarity": 0.0, "snr_db": round(snr_db, 1), "clip_ratio": round(clip_ratio, 4), "reason": "too_quiet", "learned_pairs": []}
        if clip_ratio > 0.02:
            return {"passed": False, "similarity": 0.0, "snr_db": round(snr_db, 1), "clip_ratio": round(clip_ratio, 4), "reason": "clipping", "learned_pairs": []}
        if snr_db < 8.0:
            return {"passed": False, "similarity": 0.0, "snr_db": round(snr_db, 1), "clip_ratio": round(clip_ratio, 4), "reason": "too_noisy", "learned_pairs": []}
    else:
        snr_db, clip_ratio = 20.0, 0.0

    exp_norm = idiolect.phonetic_norm(expected)
    hrd_norm = idiolect.phonetic_norm(heard)
    if not exp_norm or not hrd_norm:
        return {"passed": False, "similarity": 0.0, "snr_db": round(snr_db, 1), "clip_ratio": round(clip_ratio, 4), "reason": "no_speech", "learned_pairs": []}
    sim = _levenshtein_sim(exp_norm, hrd_norm)
    pairs = []
    ew, hw = expected.split(), heard.split()
    if len(ew) == len(hw):
        for e, h in zip(ew, hw):
            if e.lower() != h.lower() and idiolect.phonetic_norm(e) != idiolect.phonetic_norm(h):
                pairs.append((h, e))
    passed = sim >= 0.72
    return {
        "passed": passed,
        "similarity": round(sim, 3),
        "snr_db": round(snr_db, 1),
        "clip_ratio": round(clip_ratio, 4),
        "reason": "ok" if passed else "mismatch",
        "learned_pairs": pairs,
    }


def apply_certified_step(slug: str, expected: str, heard: str, duration_s: float, lang: str, raw_audio: np.ndarray | None = None) -> dict[str, Any]:
    verdict = evaluate_step(expected, heard, raw_audio)
    if verdict["passed"] and idiolect.valid_slug(slug):
        for spoken, canonical in verdict["learned_pairs"]:
            idiolect.idiolect_store.add_manual(slug, spoken, canonical)
        if duration_s > 0.25:
            idiolect.idiolect_store.observe_prosody(slug, True, expected, duration_s, lang)
    return verdict
