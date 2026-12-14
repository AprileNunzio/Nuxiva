from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
EAR_DIR = ROOT / "agenti" / "percezione" / "ear"
for p in (str(ROOT), str(EAR_DIR)):
    if p not in sys.path:
        sys.path.insert(0, p)

import enrollment_script
import enterprise
import idiolect
from agenti.chat import voice_id


class EarEnterpriseTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp_dir = Path(self._tmp.name)
        self._orig_store = idiolect.idiolect_store
        idiolect.idiolect_store = idiolect.IdiolectStore(
            store_path=self.tmp_dir / "idiolect.enc",
            key_path=self.tmp_dir / "idiolect.key",
        )

    def tearDown(self) -> None:
        idiolect.idiolect_store = self._orig_store
        self._tmp.cleanup()

    def test_guided_plan_four_locales(self) -> None:
        for lang in ("it", "en", "es", "fr"):
            steps = enrollment_script.build_guided_plan(lang, "Nuxiva")
            words = [s for s in steps if s["kind"] == "word"]
            phrases = [s for s in steps if s["kind"] == "phrase"]
            self.assertEqual(len(words), 5)
            self.assertEqual(len(phrases), 2)
            self.assertEqual(steps[0]["text"], "Nuxiva")

    def test_certified_step_passes_and_teaches_idiolect(self) -> None:
        tone = (0.18 * np.sin(2.0 * np.pi * 220.0 * np.arange(16000) / 16000.0)).astype(np.float32)
        verdict = enrollment_script.apply_certified_step(
            "marco",
            "accendi la luce in cucina",
            "accendi la luce in cusina",
            2.1,
            "it",
            tone,
        )
        self.assertTrue(verdict["passed"])
        self.assertIn(("cusina", "cucina"), verdict["learned_pairs"])
        snap = [p for p in idiolect.idiolect_store.snapshot() if p["slug"] == "marco"]
        self.assertEqual(len(snap), 1)
        self.assertGreater(snap[0]["prosody"]["samples"], 0)

    def test_certified_step_rejects_quiet_clipping_and_mismatch(self) -> None:
        silent = np.zeros(8000, dtype=np.float32)
        v_quiet = enrollment_script.evaluate_step("cucina", "cucina", silent)
        self.assertFalse(v_quiet["passed"])
        self.assertEqual(v_quiet["reason"], "too_quiet")

        clipped = np.ones(8000, dtype=np.float32)
        v_clip = enrollment_script.evaluate_step("cucina", "cucina", clipped)
        self.assertFalse(v_clip["passed"])
        self.assertEqual(v_clip["reason"], "clipping")

        clean = (0.15 * np.sin(2.0 * np.pi * 200.0 * np.arange(8000) / 16000.0)).astype(np.float32)
        v_mis = enrollment_script.evaluate_step("temperatura", "automobile", clean)
        self.assertFalse(v_mis["passed"])
        self.assertEqual(v_mis["reason"], "mismatch")

    def test_natural_voice_enrollment_triggers(self) -> None:
        prompts = [
            "avvia il sistema di riconoscimento della voce",
            "Nuxiva, attiva il riconoscimento vocale",
            "registra il mio timbro di voce",
            "impara la mia voce",
            "please start voice recognition",
            "iniciar el reconocimiento de voz",
            "lancer la reconnaissance vocale",
        ]
        for text in prompts:
            self.assertIsNotNone(voice_id.ENROLL.search(text), msg=text)

    def test_crdt_merge_excludes_guests(self) -> None:
        idiolect.idiolect_store.add_manual("anna", "scaldabagno", "caldaia")
        merged = enterprise.merge_idiolect_crdt([
            {
                "slug": "marco",
                "spoken": "luci",
                "canonical": "luce",
                "confirmations": 3,
                "rejections": 0,
                "approved": True,
                "updated_at": 1700000000.0,
            },
            {
                "slug": "guest-42",
                "spoken": "ciao",
                "canonical": "salve",
                "confirmations": 5,
                "rejections": 0,
                "approved": True,
                "updated_at": 1700000000.0,
            },
        ])
        slugs = {row["slug"] for row in merged}
        self.assertIn("anna", slugs)
        self.assertIn("marco", slugs)
        self.assertNotIn("guest-42", slugs)

    def test_dual_model_attribution_fusion(self) -> None:
        verified = enterprise.fuse_attribution(0.84, 0.81, 0.9, 0.85, True, False)
        self.assertEqual(verified["tier"], "verified")
        self.assertTrue(verified["dual_agreed"])
        media = enterprise.fuse_attribution(0.62, 0.60, 0.6, 0.2, False, True)
        self.assertEqual(media["tier"], "media")

    def test_telemetry_hub_detects_snr_drift(self) -> None:
        hub = enterprise.TelemetryHub()
        for _ in range(10):
            hub.observe("cucina", 24.0, 0.95, False)
        alert = False
        for _ in range(15):
            alert = hub.observe("cucina", 6.0, 0.60, True)
        self.assertTrue(alert)
        snap = hub.snapshot()
        room = [r for r in snap["rooms"] if r["room"] == "cucina"][0]
        self.assertTrue(room["drift_alert"])
        self.assertGreaterEqual(room["guard_triggers"], 15)

    def test_gdpr_right_to_erasure(self) -> None:
        prints_dir = self.tmp_dir / "voiceprints"
        prints_dir.mkdir(parents=True, exist_ok=True)
        (prints_dir / "luca.npy").write_bytes(b"emb")
        (prints_dir / "luca.json").write_text("{}", encoding="utf-8")
        idiolect.idiolect_store.add_manual("luca", "radiu", "radio")
        audit_log = self.tmp_dir / "gdpr_audit.jsonl"

        receipt = enterprise.gdpr_erase_person("luca", prints_dir=prints_dir, audit_log=audit_log)
        self.assertEqual(receipt["voiceprint_files"], 2)
        self.assertTrue(receipt["idiolect_removed"])
        self.assertEqual(len(receipt["receipt"]), 64)
        self.assertFalse((prints_dir / "luca.npy").exists())
        self.assertFalse((prints_dir / "luca.json").exists())
        self.assertEqual([p for p in idiolect.idiolect_store.snapshot() if p["slug"] == "luca"], [])
        logged = json.loads(audit_log.read_text(encoding="utf-8").strip())
        self.assertEqual(logged["receipt"], receipt["receipt"])


if __name__ == "__main__":
    unittest.main()
