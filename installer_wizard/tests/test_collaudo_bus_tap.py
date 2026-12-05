import types
import unittest
from unittest import mock

from agenti.collaudo import emit, taps


class BusTapTest(unittest.TestCase):
    def test_payload_keys_named_like_emit_arguments_do_not_break_the_tap(self):
        seen = []
        envelope = types.SimpleNamespace(topic="firewall.alert", origin="firewall",
                                         payload={"src": "192.168.1.9", "kind": "scan", "severity": "high"})
        with mock.patch.object(emit, "_local", seen.append):
            taps.bus_event(envelope)
        self.assertEqual(len(seen), 1)
        self.assertEqual(seen[0]["src"], "firewall")
        self.assertEqual(seen[0]["fields"]["payload_src"], "192.168.1.9")
        self.assertEqual(seen[0]["fields"]["payload_kind"], "scan")
        self.assertEqual(seen[0]["fields"]["severity"], "high")


if __name__ == "__main__":
    unittest.main()
