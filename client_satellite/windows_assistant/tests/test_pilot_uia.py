import unittest

from permissions.gate import Gate
from pilot import PilotSecurityError, UiNodeSnapshot, UiaPilotBridge


class _AllowGate:
    def check(self, req) -> None:
        return None


class PilotUiaTests(unittest.TestCase):
    def test_blocks_sensitive_app(self) -> None:
        bridge = UiaPilotBridge(_AllowGate(), max_actions=5)
        with self.assertRaises(PilotSecurityError):
            bridge.plan_click("keepassxc.exe", "Vault", [], "unlock")

    def test_blocks_password_field(self) -> None:
        bridge = UiaPilotBridge(_AllowGate(), max_actions=5)
        with self.assertRaises(PilotSecurityError):
            bridge.plan_click("notepad.exe", "Doc", [], "save", focused_is_password=True)

    def test_clicks_accessibility_node_and_scrubs_otp(self) -> None:
        bridge = UiaPilotBridge(_AllowGate(), max_actions=5)
        nodes = [
            UiNodeSnapshot("btn_1", "button", "Confirm 482910", True, False, 10, 10, 80, 30),
        ]
        res = bridge.plan_click("app.exe", "Main", nodes, "confirm")
        self.assertEqual(res.kind, "click_node")
        self.assertEqual(res.node_id, "btn_1")
        self.assertNotIn("482910", res.label)


if __name__ == "__main__":
    unittest.main()
