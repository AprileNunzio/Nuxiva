import asyncio
import unittest
from unittest import mock

from agenti.telegram import fulltext
from agenti.telegram.bot import TelegramBot


class PanelsTextTest(unittest.TestCase):
    def test_text_and_list_panels_become_plain_text(self):
        ui = {"mode": "focus", "panels": [
            {"type": "text", "title": "Risposta", "body": "Prima parte.\n\nSeconda parte."},
            {"type": "list", "title": "Punti chiave", "items": [{"label": "Uno", "value": ""}, {"label": "Due", "value": "x"}]},
        ]}
        text = fulltext.panels_text(ui)
        self.assertIn("Risposta\nPrima parte.", text)
        self.assertIn("• Uno\n• Due: x", text)

    def test_other_panels_and_empty_ui_are_ignored(self):
        self.assertEqual(fulltext.panels_text({"panels": [{"type": "image"}, {"type": "forecast", "data": {}}]}), "")
        self.assertEqual(fulltext.panels_text({}), "")
        self.assertEqual(fulltext.panels_text(None), "")

    def test_empty_bodies_are_skipped(self):
        self.assertEqual(fulltext.panels_text({"panels": [{"type": "text", "title": "T", "body": "  "}]}), "")


class ChunksTest(unittest.TestCase):
    def test_short_text_is_one_chunk(self):
        self.assertEqual(fulltext.chunks("ciao"), ["ciao"])
        self.assertEqual(fulltext.chunks(""), [])

    def test_paragraphs_are_grouped_within_the_limit(self):
        text = "\n\n".join(["a" * 30] * 5)
        parts = fulltext.chunks(text, 70)
        self.assertEqual(len(parts), 3)
        self.assertTrue(all(len(p) <= 70 for p in parts))
        self.assertEqual("\n\n".join(parts), text)

    def test_a_huge_paragraph_is_cut_on_spaces(self):
        text = " ".join(["parola"] * 200)
        parts = fulltext.chunks(text, 100)
        self.assertTrue(all(len(p) <= 100 for p in parts))
        self.assertEqual(" ".join(parts).split(), text.split())


class ChatDeliveryTest(unittest.TestCase):
    def deliver(self, result):
        bot = TelegramBot()
        sent = []

        async def handler(text, device):
            return result

        async def send(chat_id, text, **extra):
            sent.append(text)

        bot.handlers = {"chat": handler}
        with mock.patch.object(bot, "call", mock.AsyncMock()), mock.patch.object(bot, "send", send), \
                mock.patch.object(bot, "send_voice", mock.AsyncMock()) as voice:
            asyncio.run(bot._chat("1", {"voice": True}, "domanda"))
        return sent, voice

    def test_long_answers_send_the_summary_then_the_full_text(self):
        ui = {"mode": "focus", "panels": [{"type": "text", "title": "Risposta", "body": "Testo <completo> & lungo."}]}
        sent, voice = self.deliver({"reply": "Sintesi.", "ui": ui, "lang": "it"})
        self.assertEqual(sent[0], "Sintesi.")
        self.assertEqual(len(sent), 2)
        self.assertIn("Testo &lt;completo&gt; &amp; lungo.", sent[1])
        voice.assert_awaited_once()
        self.assertEqual(voice.await_args.args[1], "Sintesi.")

    def test_short_answers_send_only_the_reply(self):
        sent, _ = self.deliver({"reply": "Parigi.", "ui": {"mode": "face"}, "lang": "it"})
        self.assertEqual(sent, ["Parigi."])


if __name__ == "__main__":
    unittest.main()
