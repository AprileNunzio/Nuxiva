import asyncio
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.cameras import scene, tools_nvr

BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-cam-rules"


def rule(**over):
    base = {"id": "pkg", "name": "Pacco", "enabled": True, "kinds": ["package"], "cameras": [], "rooms": [], "zones": [], "labels": [],
            "min_confidence": 0.5, "modes": [], "occupancy": "any", "window": None, "cooldown_s": 60,
            "actions": [{"type": "notify", "text": "{label} su {camera}"}]}
    base.update(over)
    return base


@unittest.skipUnless(BIN.exists(), "motore regole non compilato")
class SceneTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        patches = [mock.patch.object(scene, "FILE", Path(self.tmp.name) / "scene.json"), mock.patch.object(scene, "RULES_BIN", BIN),
                   mock.patch.object(scene, "occupied", return_value=False)]
        for p in patches:
            p.start()
            self.addCleanup(p.stop)

    def test_invalid_rule_rejected_with_code(self):
        with self.assertRaises(scene.SceneError) as ctx:
            scene.set_rules([rule(actions=[{"type": "record", "seconds": 1}])])
        self.assertEqual(ctx.exception.code, "rule.action.invalid")
        with self.assertRaises(scene.SceneError) as ctx:
            scene.set_rules([rule(), rule()])
        self.assertEqual(ctx.exception.code, "rule.id.duplicate")

    def test_disarmed_never_fires_then_armed_fires_once_with_cooldown(self):
        scene.set_rules([rule()])
        entry = {"kind": "package", "source": "c-abc", "name": "Pacco", "text": "pacco alla porta", "at": 1_800_000_000}
        self.assertEqual(scene.evaluate(entry), [])
        scene.set_mode("away")
        first = scene.evaluate(entry)
        self.assertEqual(len(first), 1)
        self.assertEqual(first[0]["actions"][0]["text"], "Pacco su c-abc")
        self.assertEqual(scene.evaluate(entry), [])

    def test_occupancy_and_unknown_kind(self):
        scene.set_rules([rule(id="empty", kinds=["motion"], occupancy="occupied")])
        scene.set_mode("home")
        self.assertEqual(scene.evaluate({"kind": "motion", "source": "c-1", "name": "x", "text": "", "at": 1_800_000_000}), [])
        with mock.patch.object(scene, "occupied", return_value=True):
            self.assertEqual(len(scene.evaluate({"kind": "weird", "source": "c-1", "name": "x", "text": "", "at": 1_800_000_000})), 1)

    def test_set_mode_rejects_unknown(self):
        with self.assertRaises(scene.SceneError):
            scene.set_mode("panic")

    def test_alert_tool_creates_rule(self):
        row = {"id": "c-abc", "name": "Ingresso"}
        with mock.patch.object(tools_nvr, "pick", return_value=row):
            text = asyncio.run(tools_nvr.camera_alert("package", "Ingresso", "Pacco in arrivo", "true", 30))
        self.assertIn("avviso creato", text)
        saved = scene.load()["rules"][0]
        self.assertEqual((saved["occupancy"], saved["cameras"], saved["cooldown_s"]), ("empty", ["c-abc"], 30))
        self.assertEqual(asyncio.run(tools_nvr.camera_arm("away")), "allarme telecamere: away")
        with self.assertRaises(ValueError):
            asyncio.run(tools_nvr.camera_alert("ufo"))


class NoBinary(unittest.TestCase):
    def test_async_ingest_is_noop_without_binary(self):
        with mock.patch.object(scene, "RULES_BIN", Path("/nonexistent/x")):
            scene.ingest_async({"kind": "motion", "source": "c-1", "name": "x", "text": "", "at": 1})


if __name__ == "__main__":
    unittest.main()
