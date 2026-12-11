import asyncio
import json
import os
import stat
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

from server.config.env import settings
from server.features.agent_tools.render_3d.runner import RenderFailure, check_report, plan_scene
from server.features.agent_tools.render_3d.tool import render_3d_scene
from server.features.sandbox.domain.errors import SandboxUnavailableError
from server.features.sandbox.domain.report import Artifact, ExecutionReport
from server.features.sandbox.domain.spec import Language

PNG = b"\x89PNG\r\n\x1a\nDATA"
MP4 = b"\x00\x00\x00\x18ftypisom"

FAKE_PLAN = """
import json, sys
scene = json.loads(sys.stdin.read())
if scene.get("bad"):
    print(json.dumps({"status": "error", "error": "blender.error.invalid.render.width"}))
    sys.exit(2)
expected = scene.get("expected", ["render.png"])
print(json.dumps({"status": "success", "scene_json": json.dumps(scene), "expected": expected, "script": "import bpy"}))
"""


def report(artifacts, **overrides):
    values = dict(
        exit_code=0, stdout="", stderr="", timed_out=False, oom_killed=False,
        backend="gvisor", strength=2, artifacts=tuple(Artifact(n, c) for n, c in artifacts.items()),
    )
    values.update(overrides)
    return ExecutionReport(**values)


class FakeGateway:
    def __init__(self, result=None, error=None):
        self.result = result
        self.error = error
        self.specs = []

    async def run(self, spec):
        self.specs.append(spec)
        if self.error:
            raise self.error
        return self.result


class TestRender3d(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.plan_bin = os.environ.get("NUXIVA_BLENDER_PLAN_TEST_BIN") or str(self.root / "fake-plan")
        if "NUXIVA_BLENDER_PLAN_TEST_BIN" not in os.environ:
            Path(self.plan_bin).write_text(f"#!{sys.executable}\n" + textwrap.dedent(FAKE_PLAN))
            Path(self.plan_bin).chmod(stat.S_IRWXU)
        self.patch = mock.patch.multiple(settings, NUXIVA_BLENDER_PLAN_BIN=self.plan_bin, DATA_DIR=str(self.root))
        self.patch.start()

    def tearDown(self):
        self.patch.stop()
        self.tmp.cleanup()

    def scene(self):
        return {
            "render": {"width": 64, "height": 48, "samples": 4, "output": "still"},
            "camera": {"location": [6.0, -6.0, 4.0], "target": [0.0, 0.0, 0.5]},
            "objects": [{"name": "ball", "shape": "sphere", "material": {"color": [0.9, 0.2, 0.1]}}],
        }

    def test_renders_in_blender_sandbox_and_stores_privately(self):
        gateway = FakeGateway(report({"render.png": PNG}))
        result = asyncio.run(render_3d_scene(self.scene(), gateway))
        self.assertEqual(result["status"], "success")
        spec = gateway.specs[0]
        self.assertIs(spec.language, Language.BLENDER)
        self.assertEqual(spec.network.value, "none")
        self.assertIn("scene.json", spec.inputs)
        saved = result["files"][0]
        self.assertEqual(saved["mime"], "image/png")
        self.assertEqual(Path(saved["path"]).read_bytes(), PNG)
        self.assertEqual(stat.S_IMODE(os.stat(saved["path"]).st_mode), 0o600)

    def test_invalid_scene_never_reaches_sandbox(self):
        gateway = FakeGateway(report({}))
        scene = self.scene()
        scene["render"]["width"] = 100000
        if "NUXIVA_BLENDER_PLAN_TEST_BIN" not in os.environ:
            scene["bad"] = True
        result = asyncio.run(render_3d_scene(scene, gateway))
        self.assertEqual(result["status"], "error")
        self.assertIs(result["performed"], False)
        self.assertEqual(gateway.specs, [])

    def test_sandbox_unavailable_is_reported(self):
        gateway = FakeGateway(error=SandboxUnavailableError("no backend for blender"))
        result = asyncio.run(render_3d_scene(self.scene(), gateway))
        self.assertTrue(result["reason"].startswith("render.sandbox_unavailable"))

    def test_rejects_unexpected_or_fake_outputs(self):
        cases = [
            (report({"render.png": PNG, "evil.sh": b"x"}), "render.unexpected_outputs"),
            (report({"render.png": b"<html>"}), "render.bad_media"),
            (report({"render.png": PNG}, exit_code=1), "render.blender_failed"),
            (report({"render.png": PNG}, timed_out=True), "render.timeout"),
            (report({"render.png": PNG}, artifacts_truncated=True), "render.output_too_large"),
        ]
        for result, code in cases:
            with self.subTest(code=code), self.assertRaises(RenderFailure) as raised:
                check_report(result, ["render.png"])
            self.assertEqual(raised.exception.code, code)
        self.assertEqual(check_report(report({"video.mp4": MP4}), ["video.mp4"]), {"video.mp4": MP4})

    def test_too_many_frames_asks_for_video(self):
        if "NUXIVA_BLENDER_PLAN_TEST_BIN" in os.environ:
            self.skipTest("fake planner only")
        scene = {"expected": [f"frame_{i:04}.png" for i in range(1, 30)]}
        with self.assertRaises(RenderFailure) as raised:
            asyncio.run(plan_scene(self.plan_bin, scene))
        self.assertEqual(raised.exception.code, "render.too_many_frames_use_video")

    def test_plan_reply_is_json_scene(self):
        plan = asyncio.run(plan_scene(self.plan_bin, self.scene()))
        self.assertEqual(json.loads(plan["scene_json"])["objects"][0]["name"], "ball")


if __name__ == "__main__":
    unittest.main()
