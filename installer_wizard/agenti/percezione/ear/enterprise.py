from __future__ import annotations

import hashlib
import json
import logging
import os
import threading
import time
from pathlib import Path
from typing import Any

import numpy as np

import idiolect
import isolator
import native_core

log = logging.getLogger("nuxiva.ear.enterprise")

PRINTS_DIR = Path(os.environ.get("NUXIVA_VOICEPRINTS", "/var/lib/nuxiva/voiceprints"))
AUDIT_LOG = Path(os.environ.get("NUXIVA_EAR_GDPR_AUDIT", "/var/lib/nuxiva/voiceprints/gdpr_audit.jsonl"))
ECAPA_MODEL_ENV = "NUXIVA_ECAPA_MODEL"
TSE_MODEL_ENV = "NUXIVA_EAR_TSE_MODEL"


def _local_crdt_tuples() -> list[tuple[str, str, str, int, int, bool, float]]:
    rows = []
    for profile in idiolect.idiolect_store.snapshot():
        slug = str(profile["slug"])
        if slug.startswith("guest-"):
            continue
        for entry in profile["entries"]:
            rows.append((
                slug,
                str(entry["spoken"]),
                str(entry["canonical"]),
                int(entry["confirmations"]),
                int(entry["rejections"]),
                bool(entry["approved"]),
                float(entry["updated_at"]),
            ))
    return rows


def export_idiolect_crdt() -> list[dict[str, Any]]:
    return [
        {
            "slug": r[0],
            "spoken": r[1],
            "canonical": r[2],
            "confirmations": r[3],
            "rejections": r[4],
            "approved": r[5],
            "updated_at": r[6],
        }
        for r in _local_crdt_tuples()
    ]


def merge_idiolect_crdt(remote_rows: list[dict[str, Any]]) -> list[dict[str, Any]]:
    remote_tuples = []
    for item in remote_rows[:512]:
        slug = str(item.get("slug") or "")
        if not idiolect.valid_slug(slug) or slug.startswith("guest-"):
            continue
        spoken = str(item.get("spoken") or "").strip()[:80]
        canonical = str(item.get("canonical") or "").strip()[:80]
        if not spoken or not canonical:
            continue
        remote_tuples.append((
            slug,
            spoken,
            canonical,
            max(1, min(1000, int(item.get("confirmations") or 1))),
            max(0, min(1000, int(item.get("rejections") or 0))),
            bool(item.get("approved")),
            float(item.get("updated_at") or time.time()),
        ))
    local_tuples = _local_crdt_tuples()
    native_fn = native_core.symbol("ear_merge_idiolect_crdt")
    if native_fn is not None:
        merged = native_fn(local_tuples, remote_tuples)
    else:
        by_key: dict[tuple[str, str, str], tuple[str, str, str, int, int, bool, float]] = {}
        for row in local_tuples + remote_tuples:
            key = (row[0], idiolect.phonetic_norm(row[1]), row[2].lower())
            if not key[1]:
                continue
            prev = by_key.get(key)
            if prev is None:
                by_key[key] = row
            else:
                newer = row if row[6] > prev[6] else prev
                by_key[key] = (
                    row[0],
                    newer[1],
                    newer[2],
                    max(prev[3], row[3]),
                    max(prev[4], row[4]),
                    bool(prev[5] or row[5]),
                    max(prev[6], row[6]),
                )
        merged = sorted(by_key.values(), key=lambda r: (r[0], r[1]))

    for row in merged:
        slug, spoken, canonical, confs, _, approved, ts = row
        with idiolect.idiolect_store.lock:
            idiolect.idiolect_store.book.observe(slug, spoken, canonical, "crdt", approved, ts)
            if confs >= 2:
                idiolect.idiolect_store.book.observe(slug, spoken, canonical, "crdt", approved, ts)
    idiolect.idiolect_store._safe_save()
    return [
        {
            "slug": r[0],
            "spoken": r[1],
            "canonical": r[2],
            "confirmations": r[3],
            "rejections": r[4],
            "approved": r[5],
            "updated_at": r[6],
        }
        for r in merged
    ]


def fuse_attribution(
    primary_score: float,
    secondary_score: float | None = None,
    prosody_match: float = 0.8,
    doa_match: float | None = None,
    visual_present: bool | None = None,
    is_media: bool = False,
) -> dict[str, Any]:
    native_fn = native_core.symbol("ear_fuse_attribution")
    if native_fn is not None:
        conf, tier, agreed = native_fn(
            float(primary_score),
            None if secondary_score is None else float(secondary_score),
            float(prosody_match),
            None if doa_match is None else float(doa_match),
            visual_present,
            bool(is_media),
        )
        return {"confidence": round(float(conf), 3), "tier": str(tier), "dual_agreed": bool(agreed)}
    p1 = max(0.0, min(1.0, float(primary_score)))
    if secondary_score is not None:
        p2 = max(0.0, min(1.0, float(secondary_score)))
        bio = 0.55 * p1 + 0.45 * p2
        agreed = p1 >= 0.58 and p2 >= 0.58 and abs(p1 - p2) <= 0.22
    else:
        bio, agreed = p1, p1 >= 0.74
    score = 0.80 * bio + 0.10 * max(0.0, min(1.0, float(prosody_match)))
    score += 0.05 * (max(0.0, min(1.0, float(doa_match))) if doa_match is not None else bio)
    score += 0.05 if visual_present is True else (-0.08 if visual_present is False else 0.05 * bio)
    if is_media:
        score -= 0.25
    conf = max(0.0, min(1.0, score))
    if is_media and conf < 0.72:
        tier = "media"
    elif conf >= 0.72 and agreed:
        tier = "verified"
    elif conf >= 0.55:
        tier = "probable"
    else:
        tier = "guest"
    return {"confidence": round(conf, 3), "tier": tier, "dual_agreed": agreed}


class TargetSpeakerExtractor:

    def __init__(self) -> None:
        self._sess = None
        self._tried = False
        self._lock = threading.Lock()

    def _load(self):
        with self._lock:
            if self._tried:
                return self._sess
            self._tried = True
            raw = os.environ.get(TSE_MODEL_ENV, "").strip()
            if not raw:
                return None
            try:
                import onnxruntime as ort
                path = isolator.validate_onnx_path(raw)
                so = ort.SessionOptions()
                so.intra_op_num_threads = 2
                self._sess = ort.InferenceSession(str(path), so, providers=["CPUExecutionProvider"])
                return self._sess
            except (ImportError, OSError, RuntimeError, ValueError) as exc:
                log.warning("Target Speaker Extractor non disponibile: %s", exc)
                self._sess = None
                return None

    @property
    def ready(self) -> bool:
        return self._load() is not None

    def extract(self, audio: np.ndarray, target_embedding: np.ndarray | None) -> np.ndarray:
        sess = self._load()
        if sess is None or target_embedding is None:
            return audio
        try:
            x = np.asarray(audio, dtype=np.float32).reshape(1, -1)
            emb = np.asarray(target_embedding, dtype=np.float32).reshape(1, -1)
            ins = sess.get_inputs()
            out = sess.run(None, {ins[0].name: x, ins[1].name: emb})[0]
            return np.asarray(out, dtype=np.float32).reshape(-1)[: len(audio)]
        except (RuntimeError, ValueError, IndexError):
            return audio


class TelemetryHub:

    def __init__(self) -> None:
        self._lock = threading.Lock()
        rust_cls = native_core.symbol("RustMicTelemetry")
        self._rust = rust_cls() if rust_cls is not None else None
        self._rooms: dict[str, dict[str, Any]] = {}

    def observe(self, room: str, snr_db: float, agreement: float | None = None, guard_triggered: bool = False) -> bool:
        clean = str(room or "main").strip().lower()[:32] or "main"
        with self._lock:
            if self._rust is not None:
                return bool(self._rust.observe(clean, float(snr_db), agreement, bool(guard_triggered)))
            row = self._rooms.setdefault(clean, {
                "room": clean,
                "baseline_snr_db": float(snr_db),
                "current_snr_db": float(snr_db),
                "agreement_avg": 1.0,
                "guard_triggers": 0,
                "utterances": 0,
                "drift_alert": False,
            })
            row["utterances"] += 1
            if row["utterances"] <= 10:
                row["baseline_snr_db"] = row["baseline_snr_db"] * 0.8 + float(snr_db) * 0.2
            row["current_snr_db"] = row["current_snr_db"] * 0.85 + float(snr_db) * 0.15
            if agreement is not None:
                row["agreement_avg"] = row["agreement_avg"] * 0.85 + max(0.0, min(1.0, float(agreement))) * 0.15
            if guard_triggered:
                row["guard_triggers"] += 1
            row["drift_alert"] = row["utterances"] >= 6 and (row["baseline_snr_db"] - row["current_snr_db"]) >= 6.0
            return bool(row["drift_alert"])

    def snapshot(self) -> dict[str, Any]:
        with self._lock:
            rooms = list(self._rust.snapshot()) if self._rust is not None else sorted(self._rooms.values(), key=lambda r: r["room"])
        return {
            "rooms": rooms,
            "ecapa_ready": bool(os.environ.get(ECAPA_MODEL_ENV, "").strip() and Path(os.environ.get(ECAPA_MODEL_ENV, "")).is_file()),
            "tse_ready": tse_engine.ready,
            "crdt_entries": len(_local_crdt_tuples()),
        }


def gdpr_erase_person(slug: str, prints_dir: Path = PRINTS_DIR, audit_log: Path = AUDIT_LOG) -> dict[str, Any]:
    if not idiolect.valid_slug(slug):
        raise ValueError("ear.gdpr.invalid_slug")
    removed_files = 0
    for ext in ("npy", "json"):
        target = prints_dir / f"{slug}.{ext}"
        if target.exists():
            target.unlink(missing_ok=True)
            removed_files += 1
    with idiolect.idiolect_store.lock:
        idiolect_removed = bool(idiolect.idiolect_store.book.delete_profile(slug))
    if idiolect_removed:
        idiolect.idiolect_store._safe_save()
    ts = time.time()
    payload = json.dumps({"action": "gdpr.right_to_erasure", "slug": slug, "ts": ts, "voiceprint_files": removed_files, "idiolect_removed": idiolect_removed}, sort_keys=True)
    receipt = hashlib.sha256(payload.encode("utf-8")).hexdigest()
    record = {"receipt": receipt, "action": "gdpr.right_to_erasure", "slug": slug, "ts": ts, "voiceprint_files": removed_files, "idiolect_removed": idiolect_removed}
    audit_log.parent.mkdir(parents=True, exist_ok=True)
    with audit_log.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(record, ensure_ascii=False) + "\n")
    os.chmod(audit_log, 0o600)
    return record


tse_engine = TargetSpeakerExtractor()
telemetry = TelemetryHub()
