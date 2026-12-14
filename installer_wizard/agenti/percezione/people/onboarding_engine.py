from __future__ import annotations

import logging
import threading
import time
import uuid
from typing import Any

from agenti.people import mood as mood_journal
from agenti.people import onboarding_extract as extract
from agenti.people import onboarding_policy as pol
from agenti.people import people, schema, sync_board

log = logging.getLogger("nuxiva.people.onboarding")
_native_symbol = pol.native_symbol
resolve_relation = pol.resolve_relation
analyze_name = pol.analyze_name
gate_audio = pol.gate_audio


class OnboardingOrchestrator:
    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._state: dict[str, Any] | None = None
        self._rust = None

    def _existing_people(self, exclude_slug: str = "") -> list[tuple[str, str]]:
        return [
            (str(p.get("slug") or ""), str(p.get("name") or ""))
            for p in people.all_profiles(light=True)
            if p.get("slug") and p.get("slug") != exclude_slug
        ]

    def _unique_slug(self, base_name: str) -> str:
        base = people.slugify(base_name) or f"ospite-{int(time.time())}"
        if people.load(base) is None:
            return base
        for idx in range(2, 50):
            cand = f"{base}-{idx}"
            if people.load(cand) is None:
                return cand
        return f"{base}-{uuid.uuid4().hex[:4]}"

    def start(self, presenter_slug: str, target_name: str, relation_hint: str, unknown_tracks: list[int], now: float | None = None) -> dict[str, Any]:
        now = now or time.time()
        clean_name = extract.sanitize_name(target_name)
        if not clean_name:
            raise ValueError("onboarding.invalid_name")
        presenter = people.load(presenter_slug) or {}
        policy = resolve_relation(relation_hint, str(presenter.get("role") or "guest"), str(presenter.get("authorization") or ""))
        target_slug = self._unique_slug(clean_name)
        sid = uuid.uuid4().hex[:12]
        rust_cls = _native_symbol("RustOnboardingSession")
        with self._lock:
            self._rust = rust_cls(sid, presenter_slug, clean_name, target_slug, relation_hint, [int(t) for t in unknown_tracks], float(now)) if rust_cls else None
            phase = "disambiguate_target" if len(unknown_tracks) > 1 else "pending_consent"
            self._state = {
                "session_id": sid,
                "presenter_slug": presenter_slug,
                "presenter_name": str(presenter.get("name") or presenter_slug),
                "target_name": clean_name,
                "target_slug": target_slug,
                "relation_hint": relation_hint,
                "policy": policy,
                "locked_track_id": unknown_tracks[0] if len(unknown_tracks) == 1 else None,
                "phase": phase,
                "consent_granted": False,
                "chat_opt_out": False,
                "started_at": now,
                "updated_at": now,
                "questions_asked": 0,
                "face_pct": 0,
                "traits_pct": 0,
                "voice_pct": 0,
                "voice_samples": 0,
                "filled_slots": [],
                "asked_slots": [],
                "observed_traits": {},
                "learned_facts": [],
                "last_reasoning": None,
            }
            decision = self._reason_locked(0)
            self._state["last_reasoning"] = decision
            return self._snapshot_locked()

    def set_consent(self, granted: bool, now: float | None = None) -> dict[str, Any]:
        now = now or time.time()
        with self._lock:
            if not self._state:
                raise ValueError("onboarding.no_active_session")
            if self._rust is not None:
                self._rust.set_consent(bool(granted), float(now))
            self._state["updated_at"] = now
            if not granted:
                self._state["phase"] = "aborted"
                self._state["consent_granted"] = False
                snap = self._snapshot_locked()
                self._state = None
                self._rust = None
                return snap
            self._state["consent_granted"] = True
            self._state["phase"] = "active"
            self._provision_identity_locked()
            self._state["last_reasoning"] = self._reason_locked(0)
            return self._snapshot_locked()

    def _provision_identity_locked(self) -> None:
        st = self._state
        if not st:
            return
        slug, name, policy = st["target_slug"], st["target_name"], st["policy"]
        profile = people.ensure(slug, name)
        profile["first_name"] = name
        profile["role"] = policy["role"]
        profile["authorization"] = policy["authorization"]
        if policy["membership"]:
            profile["membership"] = policy["membership"]
        profile["consent"] = True
        profile["auto"] = False
        if st["presenter_slug"] and policy["canonical_relation"] != "altro":
            self._link_relation(profile, policy["inverse_relation"], st["presenter_slug"], st["presenter_name"])
        people.save(profile)
        if st["presenter_slug"] and policy["canonical_relation"] != "altro":
            presenter = people.load(st["presenter_slug"])
            if presenter is not None:
                self._link_relation(presenter, policy["canonical_relation"], slug, name)
                people.save(presenter)
        sync_board.board.start(slug, "social_onboarding")

    def _link_relation(self, profile: dict[str, Any], rel_type: str, peer_slug: str, peer_name: str) -> None:
        rels = list(profile.get("relations") or [])
        if any(r.get("person") == peer_slug and r.get("type") == rel_type for r in rels if isinstance(r, dict)):
            return
        rels.append({"type": rel_type, "person": peer_slug, "name": peer_name, "notes": "social_onboarding"})
        profile["relations"] = rels

    def ingest_vision(self, track_id: int, face_pct: int, traits: dict[str, Any] | None = None, now: float | None = None) -> dict[str, Any] | None:
        now = now or time.time()
        with self._lock:
            st = self._state
            if not st or st["phase"] != "active":
                return None
            if st["locked_track_id"] is not None and int(track_id) != int(st["locked_track_id"]):
                return None
            st["face_pct"] = max(st["face_pct"], min(100, int(face_pct)))
            obs = st["observed_traits"]
            for key, val in (traits or {}).items():
                if val is None or val == "" or val is False:
                    continue
                clean_key = str(key).strip().lower()[:24]
                obs[clean_key] = val
                if self._rust is not None:
                    self._rust.mark_trait_observed(clean_key, float(now))
            st["traits_pct"] = min(100, len(obs) * 25)
            st["updated_at"] = now
            if self._rust is not None:
                self._rust.record_progress(st["face_pct"], st["traits_pct"], st["voice_pct"], float(now))
            self._sync_traits_to_db_locked()
            return self._snapshot_locked()

    def _sync_traits_to_db_locked(self) -> None:
        st = self._state
        if not st or not st["consent_granted"]:
            return
        profile = people.load(st["target_slug"])
        if profile is None:
            return
        custom = [c for c in list(profile.get("custom") or []) if isinstance(c, dict) and not str(c.get("key") or "").startswith("vision:")]
        for k, v in st["observed_traits"].items():
            custom.append({"key": f"vision:{k}", "value": str(v)[:48]})
        profile["custom"] = custom[:40]
        people.save(profile)
        sync_board.board.ok(st["target_slug"], "social_onboarding")

    def ingest_voice(
        self,
        candidate_emb: list[float],
        presenter_emb: list[float] | None,
        snr_db: float,
        clip_ratio: float,
        duration_s: float,
        overlap: bool = False,
        target_facing: bool = True,
        now: float | None = None,
    ) -> dict[str, Any]:
        now = now or time.time()
        verdict = gate_audio(candidate_emb, presenter_emb, snr_db, clip_ratio, duration_s, overlap, target_facing)
        with self._lock:
            st = self._state
            if not st or st["phase"] != "active":
                return {"accepted": False, "verdict": verdict}
            if verdict["accept_voice"]:
                st["voice_samples"] += 1
                st["voice_pct"] = min(100, st["voice_samples"] * 25)
                st["updated_at"] = now
                if self._rust is not None:
                    self._rust.record_progress(st["face_pct"], st["traits_pct"], st["voice_pct"], float(now))
            return {"accepted": bool(verdict["accept_voice"]), "verdict": verdict, "snapshot": self._snapshot_locked()}

    def process_reply(self, text: str, now: float | None = None) -> dict[str, Any]:
        now = now or time.time()
        with self._lock:
            st = self._state
            if not st or st["phase"] != "active":
                raise ValueError("onboarding.no_active_session")
            if extract.wants_chat_opt_out(text):
                st["chat_opt_out"] = True
                if self._rust is not None:
                    self._rust.set_chat_opt_out(True, float(now))
                st["last_reasoning"] = self._reason_locked(len(text.split()))
                return {"facts_added": [], "play_music": None, "decision": st["last_reasoning"], "snapshot": self._snapshot_locked()}

            last_dec = st.get("last_reasoning") or {}
            active_topic = str(last_dec.get("topic") or "")
            added: list[dict[str, Any]] = []

            if active_topic == "spelling":
                chosen = extract.resolve_spelling_reply(text, list(last_dec.get("candidates") or []))
                if chosen:
                    self._apply_spelling_locked(chosen, now)
                    added.append({"id": uuid.uuid4().hex[:10], "field": "first_name", "value": chosen, "slot": "spelling"})
                self._mark_slot_locked("spelling", now)

            facts = extract.extract_onboarding_facts(text, active_topic)
            play_music = None
            for fact in facts:
                row = self._apply_fact_locked(fact, now)
                if row:
                    added.append(row)
                if fact["field"] == "music" and extract.wants_music_playback(text, active_topic):
                    play_music = str(fact["value"])
            if active_topic and active_topic not in st["asked_slots"]:
                st["asked_slots"].append(active_topic)
                st["questions_asked"] += 1
                if self._rust is not None:
                    self._rust.mark_slot_asked(active_topic, float(now))

            st["last_reasoning"] = self._reason_locked(len(text.split()))
            return {"facts_added": added, "play_music": play_music, "decision": st["last_reasoning"], "snapshot": self._snapshot_locked()}

    def _apply_spelling_locked(self, chosen: str, now: float) -> None:
        st = self._state
        if not st:
            return
        st["target_name"] = chosen
        profile = people.load(st["target_slug"])
        if profile is not None:
            profile["first_name"] = chosen
            last = str(profile.get("last_name") or "").strip()
            profile["name"] = f"{chosen} {last}".strip()
            people.save(profile)
        st["updated_at"] = now

    def _mark_slot_locked(self, slot: str, now: float) -> None:
        st = self._state
        if not st:
            return
        if slot not in st["filled_slots"]:
            st["filled_slots"].append(slot)
        if self._rust is not None:
            self._rust.mark_slot_filled(slot, float(now))

    def _apply_fact_locked(self, fact: dict[str, Any], now: float) -> dict[str, Any] | None:
        st = self._state
        if not st or not st["consent_granted"]:
            return None
        field = str(fact["field"])
        val = fact["value"]
        slug = st["target_slug"]
        if field == "mood":
            mood_journal.record(slug, str(val), int(fact.get("level") or 3), "", "assistente", str(fact.get("evidence") or ""))
            self._mark_slot_locked("mood", now)
            row = {"id": uuid.uuid4().hex[:10], "field": "mood", "value": str(val), "slot": "mood", "at": now}
            st["learned_facts"].insert(0, row)
            return row
        if field not in schema.FIELD_INDEX:
            return None
        profile = people.load(slug)
        if profile is None:
            return None
        if fact["kind"] == "tags":
            cur = [str(x) for x in (profile.get(field) or [])]
            if str(val).lower() in (x.lower() for x in cur):
                return None
            profile[field] = cur + [str(val)]
        else:
            profile[field] = str(val)
            if field == "last_name":
                profile["name"] = f"{profile.get('first_name') or st['target_name']} {val}".strip()
        people.save(profile)
        sync_board.board.ok(slug, "social_onboarding")
        slot = str(fact.get("slot") or field)
        self._mark_slot_locked(slot, now)
        row = {"id": uuid.uuid4().hex[:10], "field": field, "value": str(val), "slot": slot, "at": now}
        st["learned_facts"].insert(0, row)
        return row

    def undo_fact(self, fact_id: str) -> bool:
        with self._lock:
            st = self._state
            if not st:
                return False
            idx = next((i for i, r in enumerate(st["learned_facts"]) if r["id"] == fact_id), -1)
            if idx < 0:
                return False
            removed = st["learned_facts"].pop(idx)
            profile = people.load(st["target_slug"])
            if profile is not None and removed["field"] in schema.FIELD_INDEX:
                cur = profile.get(removed["field"])
                if isinstance(cur, list):
                    profile[removed["field"]] = [x for x in cur if str(x).lower() != removed["value"].lower()]
                elif str(cur) == removed["value"]:
                    profile[removed["field"]] = ""
                people.save(profile)
            return True

    def pause_chat(self, opt_out: bool = True, now: float | None = None) -> dict[str, Any]:
        now = now or time.time()
        with self._lock:
            if not self._state:
                raise ValueError("onboarding.no_active_session")
            self._state["chat_opt_out"] = bool(opt_out)
            if self._rust is not None:
                self._rust.set_chat_opt_out(bool(opt_out), float(now))
            self._state["last_reasoning"] = self._reason_locked(0)
            return self._snapshot_locked()

    def abort(self, now: float | None = None) -> dict[str, Any]:
        now = now or time.time()
        with self._lock:
            st = self._state
            if not st:
                return {"aborted": False}
            slug = st["target_slug"]
            if st["consent_granted"]:
                people.delete(slug)
                sync_board.board.forget(slug)
            if self._rust is not None:
                self._rust.abort(float(now))
            self._state = None
            self._rust = None
            return {"aborted": True, "slug": slug}

    def _reason_locked(self, last_words: int) -> dict[str, Any]:
        st = self._state
        if not st:
            return {"action": "close_gracefully", "topic": "", "uncertainty": 0.0, "self_answered": [], "candidates": [], "collision_slugs": []}
        existing = self._existing_people(exclude_slug=st["target_slug"])
        if self._rust is not None:
            return dict(self._rust.reason(existing, int(last_words)))
        analysis = analyze_name(st["target_name"], existing)
        self_ans = [f"vision:{k}" for k in st["observed_traits"]]
        if st["phase"] == "disambiguate_target":
            return {"action": "disambiguate_target", "topic": "target_face", "uncertainty": 0.95, "self_answered": self_ans, "candidates": [], "collision_slugs": []}
        if st["phase"] == "pending_consent":
            return {"action": "ask_consent", "topic": "consent", "uncertainty": 1.0, "self_answered": self_ans, "candidates": [], "collision_slugs": []}
        if st["chat_opt_out"]:
            return {"action": "silent_observe", "topic": "", "uncertainty": 0.0, "self_answered": self_ans + ["social:user_prefers_quiet"], "candidates": [], "collision_slugs": []}
        if analysis["collisions"] and "last_name" not in st["filled_slots"] and "last_name" not in st["asked_slots"]:
            return {"action": "ask_last_name", "topic": "last_name", "uncertainty": 0.92, "self_answered": self_ans, "candidates": analysis["variants"], "collision_slugs": analysis["collisions"]}
        if len(analysis["variants"]) >= 2 and "spelling" not in st["filled_slots"] and "spelling" not in st["asked_slots"]:
            return {"action": "ask_spelling", "topic": "spelling", "uncertainty": 0.84, "self_answered": self_ans, "candidates": analysis["variants"], "collision_slugs": analysis["collisions"]}
        for topic in ("mood", "age_birthday", "food_taste", "music_taste", "hobbies_drinks"):
            if topic not in st["filled_slots"] and topic not in st["asked_slots"]:
                return {"action": "ask_topic", "topic": topic, "uncertainty": 0.65, "self_answered": self_ans, "candidates": [], "collision_slugs": analysis["collisions"]}
        return {"action": "close_gracefully", "topic": "", "uncertainty": 0.0, "self_answered": self_ans, "candidates": [], "collision_slugs": analysis["collisions"]}

    def _snapshot_locked(self) -> dict[str, Any]:
        st = self._state
        if not st:
            return {"active": False}
        overall = int((st["face_pct"] + st["traits_pct"] + st["voice_pct"]) / 3)
        return {
            "active": st["phase"] in ("disambiguate_target", "pending_consent", "active"),
            "session_id": st["session_id"],
            "presenter_slug": st["presenter_slug"],
            "target_name": st["target_name"],
            "target_slug": st["target_slug"],
            "relation_hint": st["relation_hint"],
            "policy": st["policy"],
            "locked_track_id": st["locked_track_id"],
            "phase": st["phase"],
            "consent_granted": st["consent_granted"],
            "chat_opt_out": st["chat_opt_out"],
            "face_pct": st["face_pct"],
            "traits_pct": st["traits_pct"],
            "voice_pct": st["voice_pct"],
            "overall_pct": overall,
            "observed_traits": dict(st["observed_traits"]),
            "learned_facts": list(st["learned_facts"])[:30],
            "reasoning": st["last_reasoning"],
        }

    def snapshot(self) -> dict[str, Any]:
        with self._lock:
            return self._snapshot_locked()


orchestrator = OnboardingOrchestrator()
