import asyncio
import unittest
from unittest import mock

from agenti.outbound_approvals import delivery


class FakeBot:
    def __init__(self, token="t"):
        self.token = token
        self.calls = []

    async def call(self, method, **params):
        self.calls.append((method, params))
        return {}


class TelegramDeliveryTest(unittest.TestCase):
    def run_with(self, bot, target, payload):
        with mock.patch("agenti.telegram.bot.bot", bot):
            return asyncio.run(delivery.deliver_telegram(target, payload))

    def test_message_and_poll(self):
        bot = FakeBot()
        self.assertEqual(self.run_with(bot, "@canale_nuxiva", {"kind": "message", "text": "ciao"})["status"], "success")
        result = self.run_with(bot, "-100123", {"kind": "poll", "question": "Si?", "options": ["Si", "No"]})
        self.assertEqual(result["status"], "success")
        self.assertEqual(bot.calls[0], ("sendMessage", {"chat_id": "@canale_nuxiva", "text": "ciao"}))
        self.assertEqual(bot.calls[1][1]["options"], [{"text": "Si"}, {"text": "No"}])

    def test_refuses_without_token_or_with_bad_input(self):
        self.assertEqual(self.run_with(FakeBot(token=""), "@canale_nuxiva", {"text": "x"})["status"], "not_configured")
        bot = FakeBot()
        self.assertEqual(self.run_with(bot, "not a chat", {"text": "x"})["reason"], "invalid_chat")
        self.assertEqual(self.run_with(bot, "@canale_nuxiva", {"text": " "})["reason"], "empty_text")
        self.assertEqual(self.run_with(bot, "@canale_nuxiva", {"kind": "poll", "options": ["a"]})["reason"], "poll_needs_two_options")
        self.assertEqual(bot.calls, [])


class EmailDeliveryTest(unittest.TestCase):
    def test_sends_and_reports_missing_account(self):
        from agenti.agent import mailer

        async def ok(to, subject, body, files):
            return "inviata via SMTP (smtp.example)"

        async def missing(to, subject, body, files):
            raise mailer.MailUnavailable("no account")

        with mock.patch.object(mailer, "send", ok):
            result = asyncio.run(delivery.deliver_email("a@b.it", {"subject": "s", "body_text": "b"}))
        self.assertEqual(result["status"], "success")
        with mock.patch.object(mailer, "send", missing):
            result = asyncio.run(delivery.deliver_email("a@b.it", {"subject": "s", "body_text": "b"}))
        self.assertEqual(result["status"], "not_configured")


if __name__ == "__main__":
    unittest.main()


class InviteDeliveryTest(unittest.TestCase):
    def test_invite_is_attached_then_removed(self):
        seen = {}

        async def fake_send(to, subject, body, files):
            seen["name"] = files[0].name
            seen["text"] = files[0].read_text()
            seen["path"] = files[0]
            return "via smtp"

        with mock.patch("agenti.agent.mailer.send", fake_send):
            ok = asyncio.run(delivery.deliver_email("anna@example.com", {"subject": "Invito", "body_text": "ciao", "ics": "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n"}))
            bad = asyncio.run(delivery.deliver_email("anna@example.com", {"subject": "x", "body_text": "y", "ics": "<html>"}))
        self.assertEqual(ok["status"], "success")
        self.assertEqual(seen["name"], "invito.ics")
        self.assertTrue(seen["text"].startswith("BEGIN:VCALENDAR"))
        self.assertFalse(seen["path"].exists())
        self.assertEqual(bad["reason"], "invalid_invite")
