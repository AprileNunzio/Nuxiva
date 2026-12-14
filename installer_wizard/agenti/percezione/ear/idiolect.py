from __future__ import annotations

import json
import logging
import os
import re
import threading
import time
from pathlib import Path
from typing import Any

import native_core

log = logging.getLogger("nuxiva.ear.idiolect")

SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,40}$")
STORE_PATH = Path(os.environ.get("NUXIVA_IDIOLECT_STORE", "/var/lib/nuxiva/voiceprints/idiolect.enc"))
KEY_PATH = Path(os.environ.get("NUXIVA_IDIOLECT_KEY", "/var/lib/nuxiva/voiceprints/.idiolect.key"))
MAX_PHRASE = 80
DEFAULT_GUEST_TTL_S = 48.0 * 3600.0
REPAIR_WINDOW_S = 15.0

_ACCENTS = str.maketrans("àáâäãèéêëìíîïòóôöõùúûüçñ", "aaaaaeeeeiiiiooooouuuucn")
_PHONETIC = str.maketrans("qkgdvbyz", "ccctppis", "h")


def phonetic_norm(text: str) -> str:
    native_fn = native_core.symbol("ear_phonetic_norm")
    if native_fn is not None:
        return str(native_fn(str(text)))
    lowered = str(text or "").lower().translate(_ACCENTS)
    buf: list[str] = []
    prev_space = True
    for ch in lowered:
        if ch.isalnum():
            mapped = ch.translate(_PHONETIC)
            if mapped and (not buf or buf[-1] != mapped):
                buf.append(mapped)
            prev_space = False
        elif not prev_space:
            buf.append(" ")
            prev_space = True
    tokens = []
    for raw in "".join(buf).strip().split():
        tok = raw.replace("sc", "s").replace("gl", "l").replace("gn", "n")
        if len(tok) > 4 and tok[-1] in "aeiou":
            tok = tok[:-1]
        if tok:
            tokens.append(tok)
    return " ".join(tokens)


def valid_slug(slug: str | None) -> bool:
    return bool(slug and SLUG_RE.match(slug))


def _clean_phrase(raw: str) -> str | None:
    text = " ".join(str(raw or "").split()).strip()
    if len(text) < 2 or len(text) > MAX_PHRASE:
        return None
    if any(ord(c) < 32 for c in text):
        return None
    return text


def _extract_word_diffs(heard: str, corrected: str) -> list[tuple[str, str]]:
    h_words = heard.split()
    c_words = corrected.split()
    if not h_words or not c_words:
        return []
    if len(h_words) == len(c_words):
        diffs = [
            (a, b)
            for a, b in zip(h_words, c_words)
            if phonetic_norm(a) != phonetic_norm(b) and a.lower() != b.lower()
        ]
        if 1 <= len(diffs) <= 3:
            return diffs
    if len(h_words) <= 4 and len(c_words) <= 4 and phonetic_norm(heard) != phonetic_norm(corrected):
        return [(heard, corrected)]
    return []


class _PyBook:

    def __init__(self) -> None:
        self.profiles: dict[str, dict[str, Any]] = {}

    def _ensure(self, slug: str, now: float) -> dict[str, Any] | None:
        if not valid_slug(slug):
            return None
        if slug not in self.profiles:
            if len(self.profiles) >= 64:
                self.prune_expired(now)
                if len(self.profiles) >= 64:
                    return None
            is_guest = slug.startswith("guest-")
            self.profiles[slug] = {
                "slug": slug,
                "is_guest": is_guest,
                "expires_at": (now + DEFAULT_GUEST_TTL_S) if is_guest else None,
                "entries": [],
                "prosody": {"words_per_sec": 2.6, "avg_pause_s": 0.65, "samples": 0, "dominant_lang": None},
            }
        return self.profiles[slug]

    @staticmethod
    def _is_active(entry: dict[str, Any]) -> bool:
        if entry["approved"]:
            return True
        c = int(entry["confirmations"])
        r = int(entry["rejections"])
        return c >= 2 and float(entry["confidence"]) >= 0.60 and c >= r * 2 + 2

    @staticmethod
    def _recompute(entry: dict[str, Any]) -> None:
        c = float(entry["confirmations"])
        r = float(entry["rejections"])
        entry["confidence"] = round(max(0.0, min(1.0, (c + 0.5) / (c + r + 1.5))), 4)
        entry["active"] = _PyBook._is_active(entry)

    def observe(self, slug: str, spoken: str, canonical: str, source: str = "manual", approved: bool = False, now: float = 0.0) -> bool:
        s_clean = _clean_phrase(spoken)
        c_clean = _clean_phrase(canonical)
        if not s_clean or not c_clean or s_clean.lower() == c_clean.lower():
            return False
        key = phonetic_norm(s_clean)
        if not key:
            return False
        profile = self._ensure(slug, now)
        if profile is None:
            return False
        if profile["is_guest"]:
            profile["expires_at"] = now + DEFAULT_GUEST_TTL_S
        for entry in profile["entries"]:
            if entry["spoken_key"] == key and entry["canonical"].lower() == c_clean.lower():
                entry["confirmations"] += 1
                entry["approved"] = bool(entry["approved"] or approved)
                entry["source"] = str(source)[:24]
                entry["updated_at"] = now
                self._recompute(entry)
                return True
        if len(profile["entries"]) >= 128:
            return False
        row = {
            "spoken": s_clean,
            "spoken_key": key,
            "canonical": c_clean,
            "confirmations": 1,
            "rejections": 0,
            "confidence": 0.5,
            "approved": bool(approved),
            "active": bool(approved),
            "source": str(source)[:24],
            "updated_at": now,
        }
        self._recompute(row)
        profile["entries"].append(row)
        return True

    def observe_prosody(self, slug: str, words: int, duration_s: float, lang: str | None = None, now: float = 0.0) -> bool:
        if words <= 0 or duration_s < 0.25 or duration_s > 60.0:
            return False
        profile = self._ensure(slug, now)
        if profile is None:
            return False
        p = profile["prosody"]
        rate = max(0.6, min(7.0, float(words) / float(duration_s)))
        alpha = 0.35 if p["samples"] < 5 else 0.15
        p["words_per_sec"] = p["words_per_sec"] * (1.0 - alpha) + rate * alpha
        pause = 1.05 if rate < 1.8 else (0.52 if rate > 3.6 else 0.68)
        p["avg_pause_s"] = p["avg_pause_s"] * (1.0 - alpha) + pause * alpha
        p["samples"] += 1
        if lang and 2 <= len(lang.strip()) <= 5 and lang.strip().isalpha():
            p["dominant_lang"] = lang.strip().lower()
        return True

    def detect_repair(self, slug: str, prev_text: str, prev_ts: float, curr_text: str, curr_ts: float) -> bool:
        delta = curr_ts - prev_ts
        if not valid_slug(slug) or delta <= 0.0 or delta > REPAIR_WINDOW_S:
            return False
        pw = prev_text.split()
        cw = curr_text.split()
        if not pw or len(pw) != len(cw) or len(pw) > 8:
            return False
        diffs = [(a, b) for a, b in zip(pw, cw) if phonetic_norm(a) != phonetic_norm(b)]
        if len(diffs) == 1:
            return self.observe(slug, diffs[0][0], diffs[0][1], "repair", False, curr_ts)
        return False

    def end_silence(self, slug: str, now: float) -> float:
        profile = self.profiles.get(slug)
        if not profile or (profile["expires_at"] is not None and now >= profile["expires_at"]):
            return 0.65
        p = profile["prosody"]
        if p["samples"] < 3:
            return 0.65
        wps = p["words_per_sec"]
        if wps < 1.7:
            return 1.10
        if wps < 2.2:
            return 0.88
        if wps > 3.5:
            return 0.50
        return 0.65

    def apply(self, slug: str, text: str, now: float) -> tuple[str, list[tuple[str, str]]]:
        profile = self.profiles.get(slug)
        if not profile or (profile["expires_at"] is not None and now >= profile["expires_at"]):
            return text, []
        tokens = text.split()
        active = [e for e in profile["entries"] if self._is_active(e)]
        if not tokens or not active:
            return " ".join(tokens), []
        active.sort(key=lambda e: (-len(e["spoken_key"].split()), -float(e["confidence"])))
        out: list[str] = []
        applied: list[tuple[str, str]] = []
        idx = 0
        while idx < len(tokens):
            matched = False
            for entry in active:
                span = len(entry["spoken_key"].split())
                if span > 0 and idx + span <= len(tokens):
                    phrase = " ".join(tokens[idx:idx + span])
                    if phonetic_norm(phrase) == entry["spoken_key"]:
                        out.append(entry["canonical"])
                        applied.append((phrase, entry["canonical"]))
                        idx += span
                        matched = True
                        break
            if not matched:
                out.append(tokens[idx])
                idx += 1
        return " ".join(out), applied

    def hotwords(self, slug: str, limit: int = 24, now: float = 0.0) -> list[str]:
        profile = self.profiles.get(slug)
        if not profile or (profile["expires_at"] is not None and now >= profile["expires_at"]):
            return []
        active = sorted(
            [e for e in profile["entries"] if self._is_active(e)],
            key=lambda e: -float(e["confidence"]),
        )
        seen: list[str] = []
        for entry in active[:limit]:
            if entry["canonical"] not in seen:
                seen.append(entry["canonical"])
        return seen

    def _update_entry(self, slug: str, spoken: str, now: float, approve: bool) -> bool:
        profile, key = self.profiles.get(slug), phonetic_norm(spoken)
        if not profile or not key:
            return False
        for entry in profile["entries"]:
            if entry["spoken_key"] == key:
                entry["confirmations" if approve else "rejections"] += 1
                entry["approved"] = approve
                entry["updated_at"] = now
                self._recompute(entry)
                return True
        return False

    def approve(self, slug: str, spoken: str, now: float) -> bool:
        return self._update_entry(slug, spoken, now, True)

    def reject(self, slug: str, spoken: str, now: float) -> bool:
        return self._update_entry(slug, spoken, now, False)

    def remove(self, slug: str, spoken: str) -> bool:
        profile = self.profiles.get(slug)
        if not profile:
            return False
        key, before = phonetic_norm(spoken), len(profile["entries"])
        profile["entries"] = [
            e for e in profile["entries"]
            if e["spoken_key"] != key and e["spoken"].lower() != spoken.strip().lower()
        ]
        return len(profile["entries"]) < before

    def delete_profile(self, slug: str) -> bool:
        return self.profiles.pop(slug, None) is not None

    def prune_expired(self, now: float) -> int:
        expired = [k for k, p in self.profiles.items() if p["expires_at"] is not None and now >= p["expires_at"]]
        for k in expired:
            self.profiles.pop(k, None)
        return len(expired)

    def snapshot(self) -> list[dict[str, Any]]:
        now = time.time()
        return [{
            "slug": p["slug"],
            "is_guest": p["is_guest"],
            "expires_at": p["expires_at"],
            "prosody": {
                "words_per_sec": round(float(p["prosody"]["words_per_sec"]), 2),
                "avg_pause_s": round(float(p["prosody"]["avg_pause_s"]), 2),
                "end_silence_s": round(self.end_silence(p["slug"], now), 2),
                "samples": int(p["prosody"]["samples"]),
                "dominant_lang": p["prosody"]["dominant_lang"],
            },
            "entries": [{
                "spoken": e["spoken"],
                "canonical": e["canonical"],
                "confirmations": int(e["confirmations"]),
                "rejections": int(e["rejections"]),
                "confidence": round(float(e["confidence"]), 3),
                "approved": bool(e["approved"]),
                "active": bool(self._is_active(e)),
                "source": e["source"],
                "updated_at": float(e["updated_at"]),
            } for e in p["entries"]],
        } for p in self.profiles.values()]


def _fernet(key_path: Path):
    from cryptography.fernet import Fernet

    key_path.parent.mkdir(parents=True, exist_ok=True)
    if key_path.is_file():
        key = key_path.read_bytes().strip()
    else:
        key = Fernet.generate_key()
        tmp = key_path.with_suffix(".tmp")
        tmp.write_bytes(key)
        os.chmod(tmp, 0o600)
        os.replace(tmp, key_path)
    return Fernet(key)


class IdiolectStore:

    def __init__(self, store_path: Path = STORE_PATH, key_path: Path = KEY_PATH) -> None:
        self.store_path = store_path
        self.key_path = key_path
        self.lock = threading.Lock()
        rust_cls = native_core.symbol("RustIdiolectBook")
        self.book = rust_cls() if rust_cls is not None else _PyBook()
        self._last_utterance: dict[str, tuple[str, float]] = {}
        self.load()

    def load(self) -> None:
        if not self.store_path.is_file():
            return
        try:
            token = self.store_path.read_bytes()
            plain = _fernet(self.key_path).decrypt(token)
            rows = json.loads(plain.decode("utf-8"))
        except Exception as exc:
            log.warning("Archivio idioletto non decifrato: %s", exc)
            return
        if not isinstance(rows, list):
            return
        now = time.time()
        for profile in rows:
            slug = str(profile.get("slug") or "")
            if not valid_slug(slug):
                continue
            prosody = profile.get("prosody") or {}
            samples = int(prosody.get("samples") or 0)
            if samples > 0:
                wps = max(0.6, min(7.0, float(prosody.get("words_per_sec") or 2.6)))
                lang = prosody.get("dominant_lang")
                for _ in range(min(samples, 6)):
                    self.book.observe_prosody(slug, max(1, round(wps * 2.0)), 2.0, lang, now)
            for entry in profile.get("entries") or []:
                spoken = str(entry.get("spoken") or "")
                canonical = str(entry.get("canonical") or "")
                source = str(entry.get("source") or "manual")
                approved = bool(entry.get("approved"))
                confs = max(1, min(20, int(entry.get("confirmations") or 1)))
                for _ in range(confs):
                    self.book.observe(slug, spoken, canonical, source, approved, float(entry.get("updated_at") or now))
        self.book.prune_expired(now)

    def save(self) -> None:
        payload = json.dumps(self.book.snapshot(), ensure_ascii=False).encode("utf-8")
        token = _fernet(self.key_path).encrypt(payload)
        self.store_path.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.store_path.with_suffix(".tmp")
        tmp.write_bytes(token)
        os.chmod(tmp, 0o600)
        os.replace(tmp, self.store_path)

    def apply_for_speaker(self, slug: str | None, verified: bool, text: str) -> tuple[str, list[tuple[str, str]]]:
        if not verified or not valid_slug(slug) or not text.strip():
            return text, []
        now = time.time()
        with self.lock:
            prev = self._last_utterance.get(slug)
            if prev is not None:
                if self.book.detect_repair(slug, prev[0], prev[1], text, now):
                    self._safe_save()
            self._last_utterance[slug] = (text, now)
            return self.book.apply(slug, text, now)

    def observe_prosody(self, slug: str | None, verified: bool, text: str, duration_s: float, lang: str | None) -> None:
        if not verified or not valid_slug(slug):
            return
        words = len(text.split())
        if words <= 0:
            return
        with self.lock:
            if self.book.observe_prosody(slug, words, float(duration_s), lang, time.time()):
                self._safe_save()

    def observe_feedback(self, slug: str | None, heard: str, corrected: str) -> int:
        if not valid_slug(slug):
            return 0
        diffs = _extract_word_diffs(heard, corrected)
        added = 0
        now = time.time()
        with self.lock:
            for spoken, canonical in diffs:
                if self.book.observe(slug, spoken, canonical, "feedback", True, now):
                    added += 1
            if added:
                self._safe_save()
        return added

    def observe_deep_review(self, slug: str | None, fast_text: str, consensus_text: str) -> int:
        if not valid_slug(slug):
            return 0
        diffs = _extract_word_diffs(fast_text, consensus_text)
        added = 0
        now = time.time()
        with self.lock:
            for spoken, canonical in diffs:
                if self.book.observe(slug, spoken, canonical, "deep_review", False, now):
                    added += 1
            if added:
                self._safe_save()
        return added

    def add_manual(self, slug: str, spoken: str, canonical: str) -> bool:
        if not valid_slug(slug):
            return False
        with self.lock:
            ok = self.book.observe(slug, spoken, canonical, "manual", True, time.time())
            if ok:
                self._safe_save()
            return ok

    def approve_entry(self, slug: str, spoken: str) -> bool:
        if not valid_slug(slug):
            return False
        with self.lock:
            ok = self.book.approve(slug, spoken, time.time())
            if ok:
                self._safe_save()
            return ok

    def remove_entry(self, slug: str, spoken: str) -> bool:
        if not valid_slug(slug):
            return False
        with self.lock:
            ok = self.book.remove(slug, spoken)
            if ok:
                self._safe_save()
            return ok

    def snapshot(self) -> list[dict[str, Any]]:
        with self.lock:
            self.book.prune_expired(time.time())
            return self.book.snapshot()

    def hotwords_for(self, slug: str | None, limit: int = 24) -> list[str]:
        if not valid_slug(slug):
            return []
        with self.lock:
            return list(self.book.hotwords(slug, limit, time.time()))

    def end_silence_for(self, slug: str | None) -> float:
        if not valid_slug(slug):
            return 0.65
        with self.lock:
            return float(self.book.end_silence(slug, time.time()))

    def _safe_save(self) -> None:
        try:
            self.save()
        except OSError as exc:
            log.warning("Salvataggio archivio idioletto non riuscito: %s", exc)


idiolect_store = IdiolectStore()


def apply_and_learn(slug: str | None, verified: bool, text: str, duration_s: float, lang: str | None) -> tuple[str, list[tuple[str, str]]]:
    rewritten, fixes = idiolect_store.apply_for_speaker(slug, verified, text)
    idiolect_store.observe_prosody(slug, verified, rewritten, duration_s, lang)
    return rewritten, fixes
