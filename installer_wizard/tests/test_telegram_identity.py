import unittest
from unittest import mock

from state import store

from agenti.authz import gate, resolve
from agenti.authz.policy import policy
from agenti.authz.principal import ANONYMOUS, Strength, act_as, current
from agenti.chat import context as request_context
from agenti.chat import speaker
from agenti.google import commands

PROFILES = {"nunzio": {"slug": "nunzio", "role": "owner", "first_name": "Nunzio"},
            "anna": {"slug": "anna", "role": "family", "first_name": "Anna"}}
CHATS = {"42": {"person": "anna", "role": "member"}, "7": {"role": "owner"}, "9": {"role": "member"}}


def _face(slug):
    return {"slug": slug, "known": True, "confidence": 0.95, "liveness": {"state": "live"}}


class TelegramPrincipalTests(unittest.TestCase):

    def setUp(self):
        self.saved_presence = store.presence
        store.presence = {"people": [_face("nunzio")]}
        mock.patch.object(resolve, "_profile", side_effect=PROFILES.get).start()
        mock.patch.object(resolve, "_owner", return_value=PROFILES["nunzio"]).start()
        mock.patch.object(resolve, "_telegram_chat", side_effect=CHATS.get).start()
        self.token = current.set(ANONYMOUS)
        policy.apply({})

    def tearDown(self):
        mock.patch.stopall()
        current.reset(self.token)
        store.presence = self.saved_presence

    def test_paired_chat_acts_as_its_person_and_ignores_the_camera(self):
        who = resolve.for_request("telegram:42", "", "controlla se ci sono nuove email")
        self.assertEqual((who.slug, who.strength, who.factors, who.source), ("anna", Strength.SINGLE, ("telegram",), "telegram"))

    def test_owner_chat_without_person_acts_as_the_owner(self):
        self.assertEqual(resolve.for_request("telegram:7", "", "x").slug, "nunzio")

    def test_unbound_or_unknown_chats_stay_anonymous(self):
        self.assertEqual(resolve.for_request("telegram:9", "", "x"), ANONYMOUS)
        self.assertEqual(resolve.for_request("telegram:999", "", "x"), ANONYMOUS)

    def test_personal_connectors_open_but_critical_actions_stay_closed(self):
        act_as(resolve.for_request("telegram:42", "", "x"))
        self.assertTrue(gate.connector_allowed("gservices"))
        self.assertFalse(gate.tool("send_email", {}).allowed)


class TelegramGoogleIdentityTests(unittest.TestCase):

    def setUp(self):
        self.saved_presence = store.presence
        store.presence = {"people": [_face("nunzio")]}
        mock.patch.object(commands.people, "load", side_effect=PROFILES.get).start()
        mock.patch.object(speaker.people, "load", side_effect=PROFILES.get).start()
        self.device = request_context.device.set("telegram:42")
        self.token = current.set(ANONYMOUS)

    def tearDown(self):
        mock.patch.stopall()
        current.reset(self.token)
        request_context.device.reset(self.device)
        store.presence = self.saved_presence

    def test_mail_owner_is_the_paired_person_not_who_is_at_home(self):
        with mock.patch.object(resolve, "_profile", side_effect=PROFILES.get), \
                mock.patch.object(resolve, "_telegram_chat", side_effect=CHATS.get):
            act_as(resolve.for_request("telegram:42", "", "x"))
        self.assertEqual(commands._who()["slug"], "anna")
        self.assertEqual(speaker.name(), "Anna")

    def test_anonymous_chat_reads_no_mailbox(self):
        self.assertIsNone(commands._who())
        self.assertTrue(request_context.personal_channel())

    def test_display_still_uses_the_camera(self):
        request_context.device.set("kiosk")
        self.assertFalse(request_context.personal_channel())


if __name__ == "__main__":
    unittest.main()
