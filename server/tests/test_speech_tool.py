import asyncio
import stat
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

from server.config.env import settings
from server.features.agent_tools.speech.tool import synthesize_speech

FAKE = """
import json, sys
job = json.loads(sys.stdin.read())
path = job["out_dir"] + "/" + job["stem"] + ".wav"
with open(path, "wb") as handle:
    handle.write(b"RIFF\\x24\\x00\\x00\\x00WAVEfmt ")
assert job["kind"] == "speech" and job["text"] == "Ciao a tutti"
print(json.dumps({"status": "success", "files": [{"path": path, "mime": "audio/wav", "bytes": 20}]}))
"""


class TestSpeechTool(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        binary = Path(self.tmp.name, "fake-studio")
        binary.write_text(f"#!{sys.executable}\n" + textwrap.dedent(FAKE))
        binary.chmod(stat.S_IRWXU)
        self.binary = str(binary)

    def patched(self, **extra):
        values = {"NUXIVA_STUDIO_BIN": self.binary, "NUXIVA_STUDIO_ENDPOINT": "https://voice.example", "NUXIVA_STUDIO_KEY": "k" * 20,
                  "NUXIVA_STUDIO_SPEECH_MODEL": "kokoro", "DATA_DIR": self.tmp.name, **extra}
        stack = [mock.patch.object(settings, name, value) for name, value in values.items()]
        for patcher in stack:
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_not_configured_without_model(self):
        with mock.patch.object(settings, "NUXIVA_STUDIO_SPEECH_MODEL", ""):
            result = asyncio.run(synthesize_speech("Ciao"))
        self.assertEqual(result["status"], "not_configured")
        self.assertIs(result["performed"], False)

    def test_success_returns_verified_audio(self):
        self.patched()
        result = asyncio.run(synthesize_speech("  Ciao   a tutti "))
        self.assertTrue(result["performed"], result)
        self.assertEqual(result["mime"], "audio/wav")
        self.assertTrue(Path(result["filepath"]).is_file())

    def test_rejects_empty_text_and_bad_voice(self):
        self.patched()
        self.assertEqual(asyncio.run(synthesize_speech("   "))["reason"], "speech.empty_text")
        self.assertEqual(asyncio.run(synthesize_speech("Ciao", "../x"))["reason"], "speech.invalid_voice")
