from __future__ import annotations

import json
import os
import threading
import time
from pathlib import Path
from typing import Any

import native_core

DEFAULT_STORE = Path(os.environ.get("NUXIVA_SYNAPSE_STORE", "/var/lib/nuxiva/voiceprints/synapse_graph.json"))

CORE_PRIORS: list[tuple[str, str, float]] = [
    ("heavy_coat", "cold_outside", 0.82),
    ("umbrella_wet", "rain_outside", 0.88),
    ("cold_outside", "check_home_heating", 0.76),
    ("cold_outside", "offer_warm_drink", 0.62),
    ("rain_outside", "check_windows_closed", 0.80),
    ("car_approaching", "possible_household_arrival", 0.74),
    ("possible_household_arrival", "prewarm_entry_camera", 0.85),
    ("possible_household_arrival", "check_expected_commute", 0.80),
    ("doorbell_ring", "visitor_at_entrance", 0.92),
    ("glass_break", "security_threat", 0.95),
    ("smoke_alarm", "environment_danger", 0.98),
    ("person_fall", "person_danger", 0.97),
    ("vital_anomaly", "person_danger", 0.90),
    ("unknown_person_night", "security_threat", 0.84),
    ("person_tired", "lower_light_intensity", 0.64),
    ("person_stressed", "calm_response_tone", 0.78),
    ("identity_conflict", "block_profile_write", 0.99),
    ("identity_conflict", "request_disambiguation", 0.88),
    ("spoof_detected", "security_threat", 0.94),
    ("footsteps_night", "elevate_sentinel_watch", 0.79),
]

CORE_INQUIRIES: list[tuple[str, int, str]] = [
    ("is_environment_in_danger", 0, "p0_critical"),
    ("is_person_in_danger", 0, "p0_critical"),
    ("is_stimulus_authentic", 0, "p0_critical"),
    ("is_action_authorized", 0, "p0_critical"),
    ("is_person_known", 1, "p1_foreground"),
    ("is_audio_visual_consistent", 1, "p1_foreground"),
    ("is_person_trusted", 1, "p1_foreground"),
    ("has_prior_episodic_history", 1, "p1_foreground"),
    ("has_known_social_relations", 1, "p1_foreground"),
    ("is_person_distressed_or_tired", 2, "p1_foreground"),
    ("has_ambient_approach_signal", 2, "p1_foreground"),
    ("is_weather_attire_cue_active", 2, "p2_background"),
    ("is_person_carrying_items", 2, "p2_background"),
    ("has_appearance_changed", 2, "p2_background"),
    ("is_within_usual_schedule", 2, "p2_background"),
    ("is_expected_household_arrival", 2, "p2_background"),
    ("is_home_climate_aligned", 2, "p2_background"),
    ("is_co_presence_affinity_high", 2, "p2_background"),
    ("has_health_or_routine_reminder", 2, "p2_background"),
    ("is_night_unaccompanied_guest", 2, "p2_background"),
]


class SynapseCognitiveHub:
    def __init__(self, store_path: Path = DEFAULT_STORE) -> None:
        self._lock = threading.Lock()
        self._store_path = store_path
        rust_cls = native_core.symbol("RustSynapseEngine")
        self._rust = rust_cls() if rust_cls is not None else None
        self._edges: dict[tuple[str, str], dict[str, Any]] = {}
        self._episodes: dict[str, dict[str, Any]] = {}
        self._total_cycles = 0
        self._saved_cycles = 0
        self._last_report: dict[str, Any] | None = None
        self._expected_state: dict[str, str] = {}
        self._debounce_buckets: dict[str, list[tuple[float, float]]] = {}
        for src, dst, w in CORE_PRIORS:
            self._edges[(src, dst)] = {
                "source": src,
                "target": dst,
                "weight": w,
                "confirmations": 1,
                "rejections": 0,
                "origin": "prior",
            }
        self._load_persisted()

    def _load_persisted(self) -> None:
        if not self._store_path.is_file():
            return
        try:
            raw = json.loads(self._store_path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return
        for row in raw.get("edges") or []:
            if not isinstance(row, dict):
                continue
            src = str(row.get("source") or "").strip().lower()[:48]
            dst = str(row.get("target") or "").strip().lower()[:48]
            w = float(row.get("weight") or 0.5)
            origin = str(row.get("origin") or "distilled")[:24]
            if src and dst and src != dst:
                self._edges[(src, dst)] = {
                    "source": src,
                    "target": dst,
                    "weight": max(0.05, min(0.99, w)),
                    "confirmations": int(row.get("confirmations") or 1),
                    "rejections": int(row.get("rejections") or 0),
                    "origin": origin,
                }
                if self._rust is not None:
                    self._rust.upsert_edge(src, dst, w, origin)

    def _save_persisted(self) -> None:
        try:
            self._store_path.parent.mkdir(parents=True, exist_ok=True)
            learned = [e for e in self._edges.values() if e.get("origin") != "prior"]
            payload = {"edges": learned[:256], "updated_at": time.time()}
            self._store_path.write_text(json.dumps(payload, ensure_ascii=False), encoding="utf-8")
            os.chmod(self._store_path, 0o600)
        except OSError:
            return

    def record_sighting(self, slug: str, room: str, companions: list[str] | None = None, now: float | None = None) -> None:
        now = now or time.time()
        clean = str(slug or "").strip().lower()[:40]
        if not clean:
            return
        peers = [str(c).strip().lower()[:40] for c in (companions or []) if str(c).strip()]
        with self._lock:
            if self._rust is not None:
                self._rust.record_sighting(clean, str(room or "main")[:32], peers, float(now))
            ep = self._episodes.setdefault(clean, {"slug": clean, "sightings": 0, "last_room": "", "last_seen_at": 0.0, "co_present": {}})
            ep["sightings"] += 1
            ep["last_room"] = str(room or "main").strip().lower()[:32]
            ep["last_seen_at"] = now
            for p in peers:
                if p != clean:
                    ep["co_present"][p] = int(ep["co_present"].get(p, 0)) + 1

    def recall_person(self, slug: str) -> dict[str, Any] | None:
        clean = str(slug or "").strip().lower()[:40]
        with self._lock:
            if self._rust is not None:
                res = self._rust.recall_person(clean)
                return dict(res) if res is not None else None
            ep = self._episodes.get(clean)
            if ep is None:
                return None
            top = sorted(ep["co_present"].items(), key=lambda kv: kv[1], reverse=True)[:5]
            return {
                "slug": ep["slug"],
                "sightings": ep["sightings"],
                "last_room": ep["last_room"],
                "last_seen_at": ep["last_seen_at"],
                "top_companions": top,
            }

    def distill_edge(self, source: str, target: str, weight: float = 0.65, origin: str = "distilled") -> dict[str, Any]:
        s = str(source or "").strip().lower()[:48]
        t = str(target or "").strip().lower()[:48]
        if not s or not t or s == t:
            raise ValueError("synapse.invalid_edge")
        w = max(0.05, min(0.99, float(weight)))
        with self._lock:
            if self._rust is not None:
                self._rust.upsert_edge(s, t, w, origin)
            row = {"source": s, "target": t, "weight": w, "confirmations": 1, "rejections": 0, "origin": origin}
            self._edges[(s, t)] = row
            self._save_persisted()
            return dict(row)

    def reinforce(self, source: str, target: str, positive: bool) -> float | None:
        s = str(source or "").strip().lower()[:48]
        t = str(target or "").strip().lower()[:48]
        with self._lock:
            if self._rust is not None:
                res = self._rust.reinforce(s, t, bool(positive))
                if (s, t) in self._edges and res is not None:
                    self._edges[(s, t)]["weight"] = float(res)
                self._save_persisted()
                return None if res is None else float(res)
            edge = self._edges.get((s, t))
            if edge is None:
                return None
            if positive:
                edge["confirmations"] += 1
                edge["weight"] = min(0.99, edge["weight"] + 0.06)
            else:
                edge["rejections"] += 1
                edge["weight"] = max(0.0, edge["weight"] - 0.14)
            w = float(edge["weight"])
            if w < 0.12 and edge["origin"] != "prior":
                self._edges.pop((s, t), None)
            self._save_persisted()
            return w

    def remove_edge(self, source: str, target: str) -> bool:
        s = str(source or "").strip().lower()[:48]
        t = str(target or "").strip().lower()[:48]
        with self._lock:
            removed = False
            if self._rust is not None:
                removed = bool(self._rust.remove_edge(s, t))
            if (s, t) in self._edges:
                self._edges.pop((s, t), None)
                removed = True
            if removed:
                self._save_persisted()
            return removed

    def evaluate(self, facts: dict[str, str], details: dict[str, str] | None = None, novelty_score: float = 0.2) -> dict[str, Any]:
        clean_facts = {str(k).strip().lower()[:48]: str(v).strip().lower()[:16] for k, v in (facts or {}).items() if str(k).strip()}
        clean_details = {str(k).strip().lower()[:48]: str(v)[:120] for k, v in (details or {}).items() if str(k).strip()}
        with self._lock:
            if self._rust is not None:
                rep = dict(self._rust.evaluate(clean_facts, clean_details, float(novelty_score)))
                self._total_cycles = int(rep["total_cycles"])
                self._saved_cycles = int(rep["saved_cycles"])
                self._last_report = rep
                return rep
            rep = self._py_evaluate(clean_facts, clean_details, float(novelty_score))
            self._last_report = rep
            return rep

    def _py_evaluate(self, facts: dict[str, str], details: dict[str, str], novelty: float) -> dict[str, Any]:
        scores: dict[str, tuple[float, int, list[str]]] = {}
        frontier: list[tuple[str, float, int, list[str]]] = []
        blocked = {k for k, v in facts.items() if v == "false"}
        for k, v in facts.items():
            if v in ("true", "conflict"):
                act = 1.0 if v == "true" else 0.9
                scores[k] = (act, 0, [k])
                frontier.append((k, act, 0, [k]))
        for _ in range(4):
            nxt = []
            for src, act, depth, path in frontier:
                for edge in self._edges.values():
                    if edge["source"] != src or edge["target"] in blocked or edge["target"] in path:
                        continue
                    prop = act * float(edge["weight"]) * 0.82
                    if prop < 0.32:
                        continue
                    prev = scores.get(edge["target"])
                    if prev is None or prop > prev[0] + 0.01:
                        np_path = path + [edge["target"]]
                        scores[edge["target"]] = (prop, depth + 1, np_path)
                        nxt.append((edge["target"], prop, depth + 1, np_path))
            frontier = nxt
        activations = sorted(
            [{"node": k, "activation": round(v[0], 3), "hops": v[1], "via": v[2]} for k, v in scores.items() if v[1] > 0],
            key=lambda x: x["activation"],
            reverse=True,
        )
        inquiries = []
        for key, ring, prio in CORE_INQUIRIES:
            tv = facts.get(key, "unknown")
            inquiries.append({
                "key": key,
                "ring": ring,
                "priority": prio,
                "truth": tv,
                "confidence": 0.92 if tv in ("true", "false") else 0.85 if tv == "conflict" else 0.15,
                "answer_source": "unanswered" if tv == "unknown" else "local_memory_or_sensor",
                "detail": details.get(key, ""),
            })
        spawned = []
        for act in activations[:24]:
            key = f"causal_check_{act['node']}"
            spawned.append(key)
            prio = "p0_critical" if ("danger" in act["node"] or "threat" in act["node"]) else "p1_foreground" if act["hops"] <= 1 else "p2_background"
            inquiries.append({
                "key": key,
                "ring": 3,
                "priority": prio,
                "truth": facts.get(act["node"], "true"),
                "confidence": act["activation"],
                "answer_source": "spreading_activation",
                "detail": "->".join(act["via"]),
            })
        p0_danger = any(i["priority"] == "p0_critical" and ("danger" in i["key"] or "threat" in i["key"]) and i["truth"] == "true" for i in inquiries)
        conflicts = sum(1 for i in inquiries if i["truth"] == "conflict")
        resolved = sum(1 for i in inquiries if i["truth"] in ("true", "false"))
        unknowns = sum(1 for i in inquiries if i["truth"] == "unknown")
        fg_unknown = sum(1 for i in inquiries if i["priority"] == "p1_foreground" and i["truth"] == "unknown")
        unc = max(0.0, min(1.0, 0.45 * max(0.0, min(1.0, novelty)) + 0.35 * (unknowns / max(1, len(inquiries))) + (0.35 if conflicts else 0.0)))
        if p0_danger:
            route = "immediate_safety"
        elif conflicts > 0:
            route = "ask_user_clarification"
        elif unc >= 0.58 and (novelty >= 0.55 or fg_unknown >= 3):
            route = "call_llm"
        elif activations or resolved >= 4:
            route = "local_reflex"
        else:
            route = "silent_background"
        saved = route != "call_llm"
        self._total_cycles += 1
        if saved:
            self._saved_cycles += 1
        pct = round((self._saved_cycles * 100.0) / max(1, self._total_cycles), 1)
        return {
            "route": route,
            "uncertainty": round(unc, 3),
            "saved_llm_call": saved,
            "total_inquiries": len(inquiries),
            "resolved_count": resolved,
            "conflict_count": conflicts,
            "unknown_count": unknowns,
            "spawned_background": spawned,
            "inquiries": inquiries,
            "activations": activations,
            "total_cycles": self._total_cycles,
            "saved_cycles": self._saved_cycles,
            "token_savings_pct": pct,
        }

    def debounce_event(self, key: str, confidence: float, now: float | None = None, is_p0: bool = False) -> str:
        now = now or time.time()
        clean = str(key or "").strip().lower()[:48]
        if not clean or confidence <= 0.0:
            return "unknown"
        with self._lock:
            if self._rust is not None:
                return str(self._rust.debounce_event(clean, float(confidence), float(now), bool(is_p0)))
            if is_p0 and confidence >= 0.92:
                return "true"
            cutoff = now - 1.5
            bucket = [s for s in self._debounce_buckets.get(clean, []) if s[0] >= cutoff]
            bucket.append((now, max(0.0, min(1.0, float(confidence)))))
            self._debounce_buckets[clean] = bucket
            if len(bucket) < 2:
                return "unknown"
            avg = sum(s[1] for s in bucket) / len(bucket)
            return "true" if avg >= 0.55 else "unknown"

    def evaluate_predictive(
        self,
        facts: dict[str, str],
        details: dict[str, str] | None = None,
        current_activity: str = "idle",
        novelty_score: float = 0.2,
    ) -> dict[str, Any]:
        clean_facts = {str(k).strip().lower()[:48]: str(v).strip().lower()[:16] for k, v in (facts or {}).items() if str(k).strip()}
        clean_details = {str(k).strip().lower()[:48]: str(v)[:120] for k, v in (details or {}).items() if str(k).strip()}
        act = str(current_activity or "idle").strip().lower()[:32]
        with self._lock:
            if self._rust is not None:
                rep = dict(self._rust.evaluate_predictive(clean_facts, clean_details, act, float(novelty_score)))
                self._last_report = rep
                return rep
            suppressed: list[str] = []
            filtered: dict[str, str] = {}
            suppress_rules = {
                ("heavy_coat", "organizing_wardrobe"), ("heavy_coat", "cleaning"), ("heavy_coat", "laundry"),
                ("umbrella_wet", "organizing_wardrobe"), ("umbrella_wet", "cleaning"),
                ("person_tired", "exercising"), ("person_tired", "sleeping"),
                ("cough_detected", "cooking_spices"), ("carrying_luggage", "organizing_wardrobe"),
            }
            for k, v in clean_facts.items():
                if v == "true" and (k, act) in suppress_rules:
                    suppressed.append(k)
                    filtered[k] = "false"
                else:
                    filtered[k] = v
            changed = {k: v for k, v in filtered.items() if self._expected_state.get(k, "unknown") != v}
            self._expected_state.update(filtered)
            pred_err = round(len(changed) / max(1, len(filtered)), 3)
            has_danger = any(v == "true" and ("danger" in k or "alarm" in k or "gunshot" in k) for k, v in filtered.items())
            if not changed and not has_danger and novelty_score < 0.55:
                self._total_cycles += 1
                self._saved_cycles += 1
                return {
                    "prediction_error": 0.0,
                    "skipped_unchanged": True,
                    "suppressed_cues": suppressed,
                    "route": "silent_background",
                    "uncertainty": 0.0,
                    "saved_llm_call": True,
                    "total_inquiries": 0,
                    "token_savings_pct": round((self._saved_cycles * 100.0) / max(1, self._total_cycles), 1),
                }
            ev = self._py_evaluate(filtered, clean_details, float(novelty_score))
            ev["prediction_error"] = pred_err
            ev["skipped_unchanged"] = False
            ev["suppressed_cues"] = suppressed
            self._last_report = ev
            return ev

    def snapshot(self) -> dict[str, Any]:
        with self._lock:
            edges = list(self._rust.edges()) if self._rust is not None else list(self._edges.values())
            pct = round((self._saved_cycles * 100.0) / max(1, self._total_cycles), 1) if self._total_cycles else 100.0
            return {
                "total_cycles": self._total_cycles,
                "saved_cycles": self._saved_cycles,
                "token_savings_pct": pct,
                "edges_count": len(edges),
                "edges": edges[:40],
                "last_report": self._last_report,
            }


synapse_hub = SynapseCognitiveHub()
