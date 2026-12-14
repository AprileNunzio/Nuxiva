from __future__ import annotations

from dataclasses import dataclass
from typing import Awaitable, Callable

import numpy as np

import earconf
import enhance
import equalizer
import isolator
import vote

METHOD_WEIGHTS: dict[str, float] = {
    "harmochrono": 1.35,
    "spectral": 1.0,
    "raw_hp": 0.75,
}


@dataclass(frozen=True, slots=True)
class BranchResult:
    name: str
    weight: float
    audio: np.ndarray
    segments: list[dict]
    text: str


def build_branches(audio: np.ndarray, profile: enhance.NoiseProfile) -> list[tuple[str, float, np.ndarray]]:
    eq_x = equalizer.apply(audio.astype(np.float32), equalizer.EqSettings.from_env())
    spectral_raw = enhance.suppress(eq_x, profile)
    spectral_norm = enhance.normalize(spectral_raw)
    branches: list[tuple[str, float, np.ndarray]] = []
    hc = enhance.harmochrono_clean(eq_x, spectral_raw)
    if hc is not None:
        branches.append(("harmochrono", METHOD_WEIGHTS["harmochrono"], enhance.normalize(hc)))
    branches.append(("spectral", METHOD_WEIGHTS["spectral"], spectral_norm))
    if earconf.flag("NUXIVA_EAR_DEEP_RAW_BRANCH", True):
        raw_norm = enhance.normalize(enhance.highpass(eq_x))
        branches.append(("raw_hp", METHOD_WEIGHTS["raw_hp"], raw_norm))
    return branches


def _join_segments(segments: list[dict]) -> str:
    return " ".join(str(seg.get("text") or "").strip() for seg in segments if str(seg.get("text") or "").strip()).strip()


def fuse_branches(results: list[BranchResult]) -> tuple[list[dict], np.ndarray, dict]:
    non_empty = [r for r in results if r.text]
    if not non_empty:
        best = results[0]
        return best.segments, best.audio, {
            "methods": [r.name for r in results],
            "winner": best.name,
            "consensus_text": "",
            "consensus_agreement": 0.0,
            "hypotheses": {r.name: r.text for r in results},
        }
    hypotheses = [(r.text, r.weight) for r in non_empty]
    consensus_text, agreement, _ = vote.vote(hypotheses)
    consensus_words = set(consensus_text.lower().split())

    def _branch_score(branch: BranchResult) -> float:
        words = set(branch.text.lower().split())
        if not words or not consensus_words:
            return branch.weight
        overlap = len(words & consensus_words) / max(1, len(words | consensus_words))
        return overlap * branch.weight

    winner = max(non_empty, key=_branch_score)
    return winner.segments, winner.audio, {
        "methods": [r.name for r in results],
        "winner": winner.name,
        "consensus_text": consensus_text[:1000],
        "consensus_agreement": round(float(agreement), 3),
        "hypotheses": {r.name: r.text[:400] for r in results},
    }


async def analyze_chunk(
    audio: np.ndarray,
    profile: enhance.NoiseProfile,
    transcribe_fn: Callable[[np.ndarray], Awaitable[list[dict] | None]],
) -> tuple[list[dict] | None, np.ndarray, dict]:
    branches = build_branches(audio, profile)
    results: list[BranchResult] = []
    for name, weight, branch_audio in branches:
        segments = await transcribe_fn(branch_audio)
        if segments is None:
            return None, branch_audio, {}
        results.append(BranchResult(
            name=name,
            weight=weight,
            audio=branch_audio,
            segments=segments,
            text=_join_segments(segments),
        ))
    segments, best_audio, report = fuse_branches(results)
    if isolator.get_utterance_isolator() is not None:
        report["neural_isolator"] = True
    return segments, best_audio, report
