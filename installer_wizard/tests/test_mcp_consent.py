import unittest

from agenti.capabilities import consent


class ConsentTest(unittest.TestCase):
    def setUp(self):
        consent.clear()
        self.addCleanup(consent.clear)

    def test_only_a_human_decision_unlocks_the_exact_call_once(self):
        ticket = consent.request("t1", "client", "run_command", {"command": "ls"}, now=100.0)
        self.assertEqual(consent.request("t1", "client", "run_command", {"command": "ls"}, now=101.0), ticket)
        self.assertEqual(consent.redeem(ticket, "t1", "run_command", {"command": "ls"}, now=102.0), "pending")
        self.assertTrue(consent.decide(ticket, True, "nunzio", now=103.0))
        self.assertFalse(consent.decide(ticket, False, "nunzio", now=103.5))
        self.assertEqual(consent.redeem(ticket, "t2", "run_command", {"command": "ls"}, now=104.0), "mismatch")
        self.assertEqual(consent.redeem(ticket, "t1", "run_command", {"command": "rm -rf /"}, now=104.0), "mismatch")
        self.assertEqual(consent.redeem(ticket, "t1", "write_file", {"command": "ls"}, now=104.0), "mismatch")
        self.assertEqual(consent.redeem(ticket, "t1", "run_command", {"command": "ls"}, now=105.0), "approved")
        self.assertEqual(consent.redeem(ticket, "t1", "run_command", {"command": "ls"}, now=106.0), "expired")

    def test_refusal_expiry_and_forged_codes(self):
        ticket = consent.request("t1", "client", "agent_set", {"key": "x"}, now=0.0)
        self.assertTrue(consent.decide(ticket, False, "nunzio", now=1.0))
        self.assertEqual(consent.redeem(ticket, "t1", "agent_set", {"key": "x"}, now=2.0), "denied")
        late = consent.request("t1", "client", "agent_set", {"key": "x"}, now=10.0)
        self.assertFalse(consent.decide(late, True, "nunzio", now=10.0 + consent.TTL + 1))
        self.assertEqual(consent.redeem(late, "t1", "agent_set", {"key": "x"}, now=10.0 + consent.TTL + 1), "expired")
        for forged in (True, None, 7, "approved", "cs_" + "a" * 80):
            self.assertIn(consent.redeem(forged, "t1", "agent_set", {"key": "x"}, now=20.0), ("invalid", "expired"))
        self.assertEqual(consent.pending(now=20.0), [])

    def test_pending_list_is_bounded_and_previews_arguments(self):
        for index in range(consent.MAX_PENDING):
            consent.request("t1", "client", "agent_set", {"key": str(index)}, now=0.0)
        with self.assertRaises(OverflowError):
            consent.request("t1", "client", "agent_set", {"key": "over"}, now=0.0)
        consent.clear()
        consent.request("t1", "c" * 200, "agent_set", {"key": "v" * 999}, now=0.0)
        row = consent.pending(now=1.0)[0]
        self.assertEqual(len(row["label"]), 60)
        self.assertEqual(len(row["args"]["key"]), 200)
        self.assertEqual(row["expires_in"], int(consent.TTL) - 1)


if __name__ == "__main__":
    unittest.main()
