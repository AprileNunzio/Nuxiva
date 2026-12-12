import asyncio
import unittest
from unittest import mock

from agenti.cameras import listen


class ListenTests(unittest.TestCase):
    def test_pcm_scales_and_ignores_odd_byte(self):
        values = listen.pcm(b"\x00\x40\xff\x7f\x01")
        self.assertEqual(len(values), 2)
        self.assertAlmostEqual(values[0], 0.5, places=3)

    def test_cry_emits_event_once_per_cooldown(self):
        row = {"id": "c-aaaaaaaa", "name": "Culla", "kind": "ip"}
        listen.LAST.clear()
        with mock.patch.object(listen, "capture", mock.AsyncMock(return_value=[0.1] * 16000)), \
                mock.patch.object(listen.detect, "cry", return_value={"confidence": 0.8}), \
                mock.patch.object(listen.events, "add") as add:
            self.assertTrue(asyncio.run(listen.check(row)))
            self.assertFalse(asyncio.run(listen.check(row)))
        add.assert_called_once()
        self.assertEqual(add.call_args.args[0], "cry")

    def test_short_audio_is_ignored(self):
        row = {"id": "c-bbbbbbbb", "name": "X", "kind": "ip"}
        with mock.patch.object(listen, "capture", mock.AsyncMock(return_value=[0.0] * 10)):
            self.assertFalse(asyncio.run(listen.check(row)))

    def test_only_ip_cameras_with_audio_permission(self):
        self.assertFalse(listen.allowed({"id": "w-1", "kind": "local"}))
