import asyncio
import tempfile
import unittest
from unittest import mock

from server.config.env import settings
from server.features.outbound_approvals import service as outbound

from server.features.agent_tools.google_suite.tool import (
    GoogleSuiteTool,
    google_calendar_schedule,
    google_gmail_send,
    google_sheets_sync,
)
from server.features.agent_tools.outcome import NOT_CONFIGURED, performed
from server.features.agent_tools.social.tool import (
    SocialTool,
    instagram_generate_copy,
    telegram_broadcast_message,
    telegram_create_poll,
)


class TestHonestOutcomes(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        patch = mock.patch.multiple(settings, DATA_DIR=self.dir.name, NUXIVA_SECRET_KEY="s" * 64)
        patch.start()
        self.addCleanup(patch.stop)
        outbound.get_outbound_queue.cache_clear()
        self.addCleanup(outbound.get_outbound_queue.cache_clear)

    def assert_not_performed(self, result):
        self.assertIn(result["status"], (NOT_CONFIGURED, "pending_approval"))
        self.assertIs(result["performed"], False)
        self.assertFalse(performed(result))
        self.assertNotIn("delivered", result)
        self.assertNotIn("message_id", result)
        if result["status"] == "pending_approval":
            self.assertRegex(result["approval_id"], r"^[0-9a-f]{32}$")
        else:
            self.assertTrue(result["reason"])

    def test_telegram_never_claims_delivery(self):
        self.assert_not_performed(telegram_broadcast_message("@canale", "ciao"))
        self.assert_not_performed(telegram_create_poll("@canale", "Domanda?", ["Si", "No"]))

    def test_google_never_claims_actions(self):
        self.assert_not_performed(google_gmail_send("a@b.c", "Oggetto", "Testo", is_draft=False))
        self.assert_not_performed(google_gmail_send("a@b.c", "Oggetto", "Testo"))
        calendar = google_calendar_schedule("Riunione", "2026-12-11T10:00:00Z")
        self.assert_not_performed(calendar)
        self.assertNotIn("meet_link", calendar)
        sheets = google_sheets_sync("id", "Foglio", rows=[[1], [2]])
        self.assert_not_performed(sheets)
        self.assertEqual(sheets["channel"], "sheets")
        self.assertEqual(len(outbound.get_outbound_queue().list()), 3)

    def test_instagram_copy_is_unpublished_draft(self):
        draft = instagram_generate_copy("Robotica")
        self.assertTrue(performed(draft))
        self.assertIs(draft["published"], False)
        self.assertEqual(draft["kind"], "draft")
        self.assertNotIn("%", draft["full_caption"])

    def test_tools_execute_honestly(self):
        social = asyncio.run(SocialTool().execute("broadcast", channel_id="@x", text="t"))
        self.assert_not_performed(social)
        google = asyncio.run(GoogleSuiteTool().execute("calendar", summary="s", start_time_iso="t"))
        self.assert_not_performed(google)

    def test_performed_requires_success(self):
        self.assertFalse(performed({"status": "error"}))
        self.assertTrue(performed({"status": "success"}))
        self.assertFalse(performed({"status": "success", "performed": False}))


if __name__ == "__main__":
    unittest.main()
