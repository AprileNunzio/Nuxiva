import asyncio
import sys
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT), str(ROOT / "backend")]

from agenti.brain import sight


class OwnServerVisionTest(unittest.TestCase):
    def test_a_vision_model_on_the_persons_own_server_is_used(self):
        chain = mock.AsyncMock(return_value=["cloud:srv-i9/gemma4:latest", "cloud:srv-i9/qwen2.5:1.5b"])
        with mock.patch.object(sight, "chain", chain), \
                mock.patch.object(sight, "parse_ref", lambda ref: ("srv-i9", ref.split("/", 1)[1])), \
                mock.patch.object(sight, "is_cloud", lambda ref: ref.startswith("cloud:")), \
                mock.patch.object(sight.brains, "installed", mock.AsyncMock(return_value=["qwen2.5:1.5b"])), \
                mock.patch.object(sight.public_catalog, "cached", return_value={}), \
                mock.patch.object(sight.public_catalog, "for_provider", return_value=[]):
            self.assertEqual(asyncio.run(sight.models()), ["cloud:srv-i9/gemma4:latest"])


if __name__ == "__main__":
    unittest.main()
