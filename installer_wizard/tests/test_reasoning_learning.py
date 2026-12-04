import json
import tempfile
import unittest
from pathlib import Path

import native_core

NATIVE = native_core.symbol("learn_apply") is not None


def manifest(path, content, provenance="human", sources=()):
    return json.dumps({"proposals": [{"path": path, "content": content, "provenance": provenance, "sources": list(sources)}]})


@unittest.skipUnless(NATIVE, "modulo nativo assente")
class LearningWriterTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = str(Path(self.tmp.name) / "learned")
        self.apply = native_core.symbol("learn_apply")
        self.undo = native_core.symbol("learn_undo")
        self.init = native_core.symbol("learn_init")

    def tearDown(self):
        self.tmp.cleanup()

    def test_unversioned_folder_gets_dry_run(self):
        Path(self.root).mkdir()
        out = json.loads(self.apply(self.root, manifest("memory/a.md", "uno")))
        self.assertEqual(out["mode"], "dry_run")
        self.assertFalse((Path(self.root) / "memory").exists())

    def test_apply_and_undo_roundtrip(self):
        self.init(self.root)
        out = json.loads(self.apply(self.root, manifest("memory/a.md", "uno")))
        self.assertEqual(out["mode"], "applied")
        self.assertEqual((Path(self.root) / "memory/a.md").read_text(), "uno")
        self.undo(self.root, json.dumps(out["receipt"]))
        self.assertFalse((Path(self.root) / "memory/a.md").exists())

    def test_secrets_and_bad_paths_are_refused(self):
        self.init(self.root)
        with self.assertRaises(ValueError):
            self.apply(self.root, manifest("memory/a.md", "token ghp_abcdefghijklmnop1234"))
        with self.assertRaises(ValueError):
            self.apply(self.root, manifest("../x.md", "uno"))
        with self.assertRaises(ValueError):
            self.apply(self.root, manifest("wiki/a.md", "uno", "self_claimed", ["s"]))
        self.assertFalse((Path(self.root) / "memory").exists())

    def test_tampered_receipt_is_refused(self):
        self.init(self.root)
        out = json.loads(self.apply(self.root, manifest("memory/a.md", "uno")))
        out["receipt"]["changes"][0]["path"] = "memory/b.md"
        with self.assertRaises(ValueError):
            self.undo(self.root, json.dumps(out["receipt"]))
