from __future__ import annotations

import re
import unicodedata
from dataclasses import dataclass, field
from typing import Any

import earconf
from learner import current_name, get_aliases, learner

HUMAN_VOCATIVES = frozenset({
    "amore", "tesoro", "mamma", "mama", "papa", "babbo", "ragazzi", "ragazze",
    "fratello", "sorella", "zio", "zia", "nonno", "nonna", "amico", "amica",
    "bro", "fra", "vecchio", "bella", "bello", "raga", "gente",
    "honey", "babe", "baby", "mom", "mum", "dad", "guys", "bro", "dude", "man",
    "cariño", "mamá", "papá", "chicos", "chicas",
    "chéri", "chérie", "maman", "papa", "les gars",
})

SIDE_TALK_RE = re.compile(
    r"\b(?:"
    r"non parlavo con te|non dicevo a te|dicevo a (?:lui|lei|loro|te)|"
    r"passami (?:il|la|lo|l'|i|le|gli|un|una)\b|"
    r"aspetta un (?:attimo|secondo|momento) che|"
    r"scusami un (?:attimo|secondo)|vieni un (?:attimo|secondo)|"
    r"guarda (?:qui|qua|questo|questa)|senti un po'|"
    r"not talking to you|pass me the|hold on a second|"
    r"no hablaba contigo|pásame el|pásame la|"
    r"je ne te parlais pas|passe-moi"
    r")\b",
    re.I,
)

ASSISTANT_DIRECT_RE = re.compile(
    r"(?:\?\s*$"
    r"|^\s*(?:come|cosa|che|chi|dove|quando|perché|perche|quanto|quanti|quante|quale|quali|"
    r"dimmi|dici|spiegami|spiega|fammi|fai|puoi|potresti|riusciresti|riesci|sai|sapresti|"
    r"cerca|trova|apri|chiudi|accendi|spegni|metti|togli|alza|abbassa|imposta|avvia|ferma|stop|"
    r"ricordami|aggiungi|scrivi|leggi|traduci|calcola|controlla|verifica|mostrami|mostra|aiutami|"
    r"how|what|who|where|when|why|can you|could you|tell me|explain|show me|find|search|open|close|turn on|turn off|play|stop|set|"
    r"cómo|qué|dime|explica|puedes|busca|abre|cierra|enciende|apaga|"
    r"comment|quoi|dis-moi|explique|peux-tu|cherche|ouvre|ferme|allume|éteins)\b)",
    re.I,
)

THIRD_PERSON_PREP_RE = re.compile(
    r"\b(?:di|del|della|con|su|per|da|questo|questa|il|la|lo)\s+{name}\b"
    r"|\b{name}\s+(?:è|era|non|fa|ha|sta|dice|capisce|funziona|sembra|is|was|doesn't|does|has)\b",
    re.I,
)

WORD_RE = re.compile(r"[a-zàèéìòùüñç']+", re.I)
GREETING_PREFIX = frozenset({"hey", "hei", "ehi", "hi", "ciao", "scusa", "senti", "oye", "salut", "ok", "okay"})


def enabled() -> bool:
    if not earconf.flag("NUXIVA_EAR_ADDRESSEE_FILTER", True):
        return False
    try:
        try:
            from agenti.ear.algorithms import active_vad_algorithm
        except ImportError:
            from algorithms import active_vad_algorithm
        return active_vad_algorithm() != "silero_energy_vad"
    except Exception:
        return True


def _plain(word: str) -> str:
    return "".join(c for c in unicodedata.normalize("NFD", word.lower()) if unicodedata.category(c) != "Mn")


def _assistant_names() -> set[str]:
    names = {_plain(current_name()), "nuxiva"}
    for alias in get_aliases():
        if alias:
            names.add(_plain(alias))
    return names


def _known_people_names() -> set[str]:
    assistant = _assistant_names()
    raw = learner.hotwords()
    out: set[str] = set()
    for token in WORD_RE.findall(raw or ""):
        norm = _plain(token)
        if len(norm) >= 3 and norm not in assistant:
            out.add(norm)
    return out


def _starts_with_other_person(text: str, extra_names: set[str] | None = None) -> str | None:
    tokens = [_plain(w) for w in WORD_RE.findall(text or "")][:4]
    if not tokens:
        return None
    idx = 1 if tokens[0] in GREETING_PREFIX and len(tokens) > 1 else 0
    candidate = tokens[idx]
    assistant = _assistant_names()
    if candidate in assistant:
        return None
    others = HUMAN_VOCATIVES | _known_people_names() | (extra_names or set())
    if candidate in others:
        return candidate
    return None


def _third_person_mention(text: str) -> bool:
    name = re.escape(current_name())
    pat = re.compile(THIRD_PERSON_PREP_RE.pattern.format(name=name), re.I)
    return bool(pat.search(text or ""))


@dataclass(frozen=True, slots=True)
class AddresseeVerdict:
    directed: bool
    score: float
    reason: str
    signals: dict[str, Any] = field(default_factory=dict)


def evaluate(
    text: str,
    *,
    woke: bool = False,
    followup: bool = False,
    expected: bool = False,
    turn: dict[str, Any] | None = None,
    alone: str | None = None,
    visual: Any = None,
    extra_people: set[str] | None = None,
) -> AddresseeVerdict:
    """Zero-token local classifier deciding whether speech is addressed to Nuxiva or other people."""
    clean = (text or "").strip()
    if not clean:
        return AddresseeVerdict(False, 0.0, "empty")
    if not enabled():
        return AddresseeVerdict(True, 1.0, "filter_disabled")

    turn = turn or {}
    signals: dict[str, Any] = {}
    wake_hit = learner.find_wake(clean)

    # 1. Explicit wakeword or direct wakeup
    if woke or expected:
        other = _starts_with_other_person(clean, extra_people)
        if not wake_hit and other and not expected:
            signals["other_vocative"] = other
            return AddresseeVerdict(False, 0.15, "other_person_vocative", signals)
        if woke and SIDE_TALK_RE.search(clean) and not wake_hit:
            signals["side_talk"] = True
            return AddresseeVerdict(False, 0.2, "side_talk", signals)
        signals["woke"] = True
        return AddresseeVerdict(True, 0.95, "wakeword", signals)

    if wake_hit and wake_hit[0] < 3:
        if _third_person_mention(clean) and wake_hit[0] > 0:
            signals["third_person"] = True
            return AddresseeVerdict(False, 0.2, "third_person_mention", signals)
        signals["wake_in_text"] = True
        return AddresseeVerdict(True, 0.92, "wake_in_text", signals)

    # 2. Check explicit human-to-human cues
    other = _starts_with_other_person(clean, extra_people)
    if other:
        signals["other_vocative"] = other
        return AddresseeVerdict(False, 0.1, "other_person_vocative", signals)

    if SIDE_TALK_RE.search(clean):
        signals["side_talk"] = True
        return AddresseeVerdict(False, 0.12, "side_talk", signals)

    if _third_person_mention(clean):
        signals["third_person"] = True
        return AddresseeVerdict(False, 0.18, "third_person_mention", signals)

    # 3. Follow-up / continuous conversation scoring (zero LLM tokens)
    if not followup:
        return AddresseeVerdict(False, 0.1, "not_in_conversation", signals)

    score = 0.55
    voices_active = int(turn.get("voices_active") or 0)
    same_speaker = turn.get("same_speaker")
    mixed = bool(turn.get("mixed_speakers"))
    people_count = int(getattr(visual, "people_count", 0) or 0) if visual is not None else 0
    facing = bool(getattr(visual, "speaker_visible", False) and getattr(visual, "lips_moving", False)) if visual is not None else False
    multi_person = (voices_active > 1) or (people_count > 1) or mixed

    signals.update({
        "voices_active": voices_active,
        "same_speaker": same_speaker,
        "mixed_speakers": mixed,
        "people_count": people_count,
        "facing": facing,
    })

    if mixed:
        score -= 0.35
    if voices_active > 1:
        score -= 0.22
    if people_count > 1:
        score -= 0.18
    if same_speaker is False:
        score -= 0.25
    elif same_speaker is True:
        score += 0.15
    if alone and not multi_person:
        score += 0.18
    if facing:
        score += 0.22
    if ASSISTANT_DIRECT_RE.search(clean):
        signals["direct_cue"] = True
        score += 0.22

    # Short social interjections with multiple people present are usually human-to-human
    word_count = len(WORD_RE.findall(clean))
    if multi_person and word_count <= 2 and not signals.get("direct_cue"):
        score -= 0.20

    score = max(0.0, min(1.0, round(score, 3)))
    threshold = 0.58 if multi_person else 0.45
    directed = score >= threshold
    reason = "followup_directed" if directed else ("multi_speaker_other" if multi_person else "low_confidence")
    return AddresseeVerdict(directed, score, reason, signals)
