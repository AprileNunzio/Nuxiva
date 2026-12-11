import asyncio
import os
import stat
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.agent import registry
from agenti.pianificazione import agenda
from agenti.pianificazione.tools import agenda_tools

REAL_BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-agenda"
CAL = (
    "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Dentista\r\nDTSTART:{day}T100000\r\nDTEND:{day}T110000\r\n"
    "END:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nSUMMARY:Riunione\r\nDTSTART:{day}T103000\r\nDTEND:{day}T113000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
)


def run(coro):
    return asyncio.run(coro)


class AgendaSourcesTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        patcher = mock.patch.dict(os.environ, {"NUXIVA_AGENDA_DATA": self.tmp.name})
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_tools_are_registered(self):
        for name in ("agenda_add_calendar", "agenda_list", "agenda_free_slots", "agenda_invite"):
            self.assertEqual(registry.TOOLS[name]["agent"], "pianificazione")

    def test_unsafe_sources_are_refused(self):
        for url in ("http://calendar.example/x.ics", "https://127.0.0.1/x.ics", "file:///etc/passwd", "https://10.0.0.5/cal"):
            self.assertNotIn("collegato", run(agenda_tools.agenda_add_calendar("Lavoro", url)))
        self.assertEqual(agenda.load("ospite"), [])

    def test_sources_are_stored_privately_and_masked(self):
        with mock.patch.object(agenda, "check", mock.AsyncMock()):
            text = run(agenda_tools.agenda_add_calendar("Lavoro", "webcal://calendar.example/private-secret-token/basic.ics"))
        self.assertIn("https://calendar.example/…", text)
        self.assertNotIn("secret", text)
        self.assertEqual(stat.S_IMODE(Path(self.tmp.name, "ospite.json").stat().st_mode), 0o600)
        self.assertEqual(agenda.load("ospite")[0]["url"], "https://calendar.example/private-secret-token/basic.ics")

    def test_without_calendars_the_person_is_told(self):
        with mock.patch.dict(os.environ, {"NUXIVA_AGENDA_BIN": str(REAL_BIN)}):
            self.assertIn("nessun calendario", run(agenda_tools.agenda_list()).lower())

    def test_invalid_attendees_are_refused(self):
        self.assertIn("indirizzi email", run(agenda_tools.agenda_invite("Call", "2026-12-15T10:00", "2026-12-15T11:00", "nope")))


@unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-agenda non compilato")
class AgendaEngineTest(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.dict(os.environ, {"NUXIVA_AGENDA_BIN": str(REAL_BIN)})
        patcher.start()
        self.addCleanup(patcher.stop)
        day = agenda.window(2)["to"][:10].replace("-", "")
        self.calendars = mock.patch.object(agenda, "calendars", mock.AsyncMock(return_value=[CAL.format(day=day)]))
        self.calendars.start()
        self.addCleanup(self.calendars.stop)

    def test_events_and_overlaps(self):
        text = run(agenda_tools.agenda_list(3))
        self.assertIn("Dentista", text)
        self.assertIn("Sovrapposizioni", text)

    def test_free_slots_avoid_busy_time(self):
        text = run(agenda_tools.agenda_free_slots(3, "00:00", "24:00", 30))
        self.assertIn("Fasce libere", text)
        self.assertNotIn("10:30", text.split("Fasce libere:")[1].split("\n")[0][:5])

    def test_invite_only_waits_for_approval(self):
        sent = []
        with tempfile.TemporaryDirectory() as folder, mock.patch.dict(os.environ, {"NUXIVA_OUTBOUND_DATA": folder, "NUXIVA_SECRET_KEY": "k" * 64}):
            from agenti.outbound_approvals import api

            api._queue.cache_clear()
            with mock.patch("agenti.agent.mailer.send", mock.AsyncMock(side_effect=lambda *a: sent.append(a))):
                text = run(agenda_tools.agenda_invite("Revisione", "2026-12-15T10:00", "2026-12-15T11:00", "anna@example.com, luca@example.com"))
            items = api._queue().list(None)
            api._queue.cache_clear()
        self.assertIn("2 email in attesa", text)
        self.assertEqual(sent, [])
        self.assertEqual(len(items), 2)
        self.assertTrue(items[0].payload["ics"].startswith("BEGIN:VCALENDAR"))
