import sys
import tempfile
import unittest
from pathlib import Path

EAR_DIR = Path(__file__).resolve().parents[1] / "agenti" / "percezione" / "ear"
BACKEND_DIR = Path(__file__).resolve().parents[1] / "backend"
for p in (str(EAR_DIR), str(BACKEND_DIR)):
    if p not in sys.path:
        sys.path.insert(0, p)

import idiolect


class EarIdiolectTests(unittest.TestCase):

    def test_encrypted_persistence_never_writes_plaintext(self):
        with tempfile.TemporaryDirectory() as tmp:
            store_path = Path(tmp) / "idiolect.enc"
            key_path = Path(tmp) / ".idiolect.key"
            store = idiolect.IdiolectStore(store_path=store_path, key_path=key_path)
            self.assertTrue(store.add_manual("nonno", "appiccia", "accendi"))
            raw_bytes = store_path.read_bytes()
            self.assertNotIn(b"appiccia", raw_bytes)
            self.assertNotIn(b"accendi", raw_bytes)

            reloaded = idiolect.IdiolectStore(store_path=store_path, key_path=key_path)
            rewritten, fixes = reloaded.apply_for_speaker("nonno", True, "apicia la luce")
            self.assertEqual(rewritten, "accendi la luce")
            self.assertEqual(len(fixes), 1)

    def test_unverified_speaker_never_rewrites_and_isolates_people(self):
        with tempfile.TemporaryDirectory() as tmp:
            store = idiolect.IdiolectStore(Path(tmp) / "i.enc", Path(tmp) / ".i.key")
            store.add_manual("nonno", "stuta", "spegni")

            unverified, fixes = store.apply_for_speaker("nonno", False, "stuta la luce")
            self.assertEqual(unverified, "stuta la luce")
            self.assertEqual(fixes, [])

            other, fixes2 = store.apply_for_speaker("anna", True, "stuta la luce")
            self.assertEqual(other, "stuta la luce")
            self.assertEqual(fixes2, [])

    def test_evidence_gate_for_deep_review_and_manual_approval(self):
        with tempfile.TemporaryDirectory() as tmp:
            store = idiolect.IdiolectStore(Path(tmp) / "i.enc", Path(tmp) / ".i.key")
            self.assertEqual(store.observe_deep_review("marco", "stuta la tv", "spegni la tv"), 1)
            text1, _ = store.apply_for_speaker("marco", True, "stuta la tv")
            self.assertEqual(text1, "stuta la tv")

            self.assertTrue(store.approve_entry("marco", "stuta"))
            text2, _ = store.apply_for_speaker("marco", True, "stuta la radio")
            self.assertEqual(text2, "spegni la radio")

    def test_prosody_adapts_end_silence(self):
        with tempfile.TemporaryDirectory() as tmp:
            store = idiolect.IdiolectStore(Path(tmp) / "i.enc", Path(tmp) / ".i.key")
            for _ in range(5):
                store.observe_prosody("lento", True, "ciao come stai", 2.5, "it")
                store.observe_prosody("veloce", True, "accendi subito tutte le luci del salotto ora", 1.8, "it")
            self.assertGreaterEqual(store.end_silence_for("lento"), 0.88)
            self.assertLessEqual(store.end_silence_for("veloce"), 0.55)

    def test_feedback_extracts_diff_and_remove_cleans_entry(self):
        with tempfile.TemporaryDirectory() as tmp:
            store = idiolect.IdiolectStore(Path(tmp) / "i.enc", Path(tmp) / ".i.key")
            added = store.observe_feedback("luca", "appiccia la luce", "accendi la luce")
            self.assertEqual(added, 1)
            rewritten, _ = store.apply_for_speaker("luca", True, "appiccia la luce")
            self.assertEqual(rewritten, "accendi la luce")
            self.assertTrue(store.remove_entry("luca", "appiccia"))
            after, _ = store.apply_for_speaker("luca", True, "appiccia la luce")
            self.assertEqual(after, "appiccia la luce")


if __name__ == "__main__":
    unittest.main()
