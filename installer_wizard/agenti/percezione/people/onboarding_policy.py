from __future__ import annotations

import math
from typing import Any


def native_symbol(name: str):
    try:
        import nuxiva_native
        return getattr(nuxiva_native, name, None)
    except ImportError:
        return None


def py_phonetic(raw: str) -> str:
    low = "".join(c for c in raw.strip().lower() if c.isalpha())
    for a, b in (("ph", "f"), ("ch", "k"), ("ck", "k"), ("qu", "k"), ("th", "t")):
        low = low.replace(a, b)
    out, prev = [], ""
    for i, ch in enumerate(low):
        if ch == "h":
            continue
        nxt = low[i + 1] if i + 1 < len(low) else ""
        m = ("s" if nxt in ("e", "i") else "k") if ch == "c" else "i" if ch in ("y", "j") else "s" if ch in ("x", "z") else ch
        if m != prev:
            out.append(m)
            prev = m
    return "".join(out)


def _py_relation_policy(raw_rel: str, presenter_role: str, presenter_auth: str) -> dict[str, str]:
    rank_map = {"critical": 5, "files": 4, "personal": 3, "home": 2, "info": 1}
    role_cap = {"owner": 5, "family": 3, "staff": 2}.get(presenter_role.lower(), 1)
    cap = rank_map.get(presenter_auth.lower(), 0) or role_cap
    table = {
        "sorella": ("fratello", "fratello", "family", 2, "home"),
        "fratello": ("fratello", "fratello", "family", 2, "home"),
        "sister": ("fratello", "fratello", "family", 2, "home"),
        "brother": ("fratello", "fratello", "family", 2, "home"),
        "coniuge": ("coniuge", "coniuge", "family", 3, "home"),
        "moglie": ("coniuge", "coniuge", "family", 3, "home"),
        "marito": ("coniuge", "coniuge", "family", 3, "home"),
        "partner": ("partner", "partner", "family", 3, "home"),
        "compagna": ("partner", "partner", "family", 3, "home"),
        "compagno": ("partner", "partner", "family", 3, "home"),
        "fidanzata": ("fidanzato", "fidanzato", "family", 2, "home"),
        "fidanzato": ("fidanzato", "fidanzato", "family", 2, "home"),
        "madre": ("madre", "figlio", "family", 3, "home"),
        "mamma": ("madre", "figlio", "family", 3, "home"),
        "padre": ("padre", "figlio", "family", 3, "home"),
        "figlia": ("figlio", "genitore", "family", 2, "home"),
        "figlio": ("figlio", "genitore", "family", 2, "home"),
        "amica": ("amico", "amico", "friend", 1, ""),
        "amico": ("amico", "amico", "friend", 1, ""),
        "collega": ("collega", "collega", "friend", 1, "business"),
    }
    can, inv, role, desired, memb = table.get(raw_rel.strip().lower(), ("altro", "altro", "guest", 1, ""))
    granted = max(1, min(desired, cap))
    auth = {5: "critical", 4: "files", 3: "personal", 2: "home"}.get(granted, "info")
    return {"canonical_relation": can, "inverse_relation": inv, "role": role, "authorization": auth, "membership": memb}


def resolve_relation(raw_rel: str, presenter_role: str, presenter_auth: str) -> dict[str, str]:
    fn = native_symbol("onboarding_relation_policy")
    if fn is not None:
        return dict(fn(raw_rel, presenter_role, presenter_auth))
    return _py_relation_policy(raw_rel, presenter_role, presenter_auth)


def analyze_name(name: str, existing: list[tuple[str, str]]) -> dict[str, Any]:
    fn = native_symbol("onboarding_name_analysis")
    if fn is not None:
        return dict(fn(name, existing))
    sig = py_phonetic(name)
    low = name.strip().lower()
    variants = []
    for a, b in (("ka", "ca"), ("ca", "ka"), ("ph", "f"), ("cr", "chr")):
        if a in low:
            cand = low.replace(a, b, 1)
            if cand != low and py_phonetic(cand) == sig:
                variants = [name[0].upper() + name[1:], cand[0].upper() + cand[1:]]
                break
    collisions = [slug for slug, ename in existing if py_phonetic(ename.split(" ")[0]) == sig]
    return {"phonetic": sig, "variants": variants, "collisions": collisions}


def gate_audio(
    candidate_emb: list[float],
    presenter_emb: list[float] | None,
    snr_db: float,
    clip_ratio: float,
    duration_s: float,
    overlap: bool,
    target_facing: bool,
) -> dict[str, Any]:
    fn = native_symbol("onboarding_gate_audio")
    if fn is not None:
        return dict(fn(candidate_emb, presenter_emb, float(snr_db), float(clip_ratio), float(duration_s), bool(overlap), bool(target_facing)))
    sim = 0.0
    if presenter_emb and len(presenter_emb) == len(candidate_emb):
        dot = sum(x * y for x, y in zip(candidate_emb, presenter_emb))
        na = math.sqrt(sum(x * x for x in candidate_emb))
        nb = math.sqrt(sum(y * y for y in presenter_emb))
        sim = dot / (na * nb) if na * nb > 1e-12 else 0.0
    if overlap:
        return {"accept_voice": False, "reason": "overlap_detected", "presenter_similarity": sim, "quality_score": 0.0}
    if sim >= 0.52:
        return {"accept_voice": False, "reason": "presenter_voice_detected", "presenter_similarity": sim, "quality_score": 0.0}
    if duration_s < 1.2:
        return {"accept_voice": False, "reason": "too_short", "presenter_similarity": sim, "quality_score": 0.0}
    if clip_ratio > 0.015:
        return {"accept_voice": False, "reason": "clipping", "presenter_similarity": sim, "quality_score": 0.0}
    if snr_db < 12.0:
        return {"accept_voice": False, "reason": "too_noisy", "presenter_similarity": sim, "quality_score": 0.0}
    if not target_facing and presenter_emb is None:
        return {"accept_voice": False, "reason": "target_not_facing", "presenter_similarity": sim, "quality_score": 0.0}
    q = max(0.0, min(1.0, 0.45 * min(1.0, (snr_db - 12.0) / 18.0) + 0.25 * min(1.0, (duration_s - 1.2) / 3.0) + 0.30 * max(0.0, 1.0 - max(0.0, sim))))
    return {"accept_voice": True, "reason": "accepted", "presenter_similarity": sim, "quality_score": round(q, 3)}
