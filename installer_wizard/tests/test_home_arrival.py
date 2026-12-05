import time
import unittest
from types import SimpleNamespace
from unittest import mock

from agenti.home_assistant import home
from agenti.people import arrivals, home_state, presence
from agenti.people.presence import GREET_AGAIN_AFTER, PresenceMonitor

PERSONS = {"person.nunzio": {"name": "Nunzio"}, "person.angelika_karolina_sarna": {"name": "Angelika Karolina Sarna"}}


def ha(state: str, changed: float):
    return SimpleNamespace(entities=dict(PERSONS), states={"person.nunzio": {"state": state, "lc": changed}})


class HomeStateTest(unittest.TestCase):
    def test_the_person_is_found_by_full_or_unique_first_name(self):
        self.assertEqual(home_state.person_entity("Nunzio Aprile", PERSONS), "person.nunzio")
        self.assertEqual(home_state.person_entity("Angelika Karolina Sarna", PERSONS), "person.angelika_karolina_sarna")
        self.assertIsNone(home_state.person_entity("Mario Rossi", PERSONS))

    def test_a_phone_that_never_left_means_no_arrival(self):
        with mock.patch.object(home, "brain", ha("home", 1_000.0)):
            self.assertEqual(home_state.arrived("Nunzio Aprile", 5_000.0, "entrance"), (False, "phone_home"))

    def test_a_phone_back_home_after_the_last_sighting_is_an_arrival(self):
        with mock.patch.object(home, "brain", ha("home", 9_000.0)):
            self.assertEqual(home_state.arrived("Nunzio Aprile", 5_000.0), (True, "phone_returned"))
        with mock.patch.object(home, "brain", ha("not_home", 9_000.0)):
            self.assertEqual(home_state.arrived("Nunzio Aprile", 5_000.0), (True, "phone_away"))

    def test_without_a_phone_only_the_entrance_camera_counts(self):
        with mock.patch.object(home, "brain", SimpleNamespace(entities={}, states={})):
            self.assertEqual(home_state.arrived("Mario Rossi", 5_000.0, "room"), (False, "room_camera"))
            self.assertEqual(home_state.arrived("Mario Rossi", 5_000.0, "entrance"), (True, "entrance_camera"))


class PresenceArrivalTest(unittest.TestCase):
    def setUp(self):
        arrivals.clear()
        self.monitor = PresenceMonitor()
        self.greets = []
        self.monitor._greet = lambda text, names, slug="", timing=None: self.greets.append(text)

    def tearDown(self):
        arrivals.clear()

    def see(self, now: float):
        person = {"slug": "nunzio-aprile", "name": "Nunzio Aprile", "known": True, "near": True, "since": now - 5}
        clock = SimpleNamespace(time=lambda: now, localtime=time.localtime, strftime=time.strftime, monotonic=time.monotonic)
        with mock.patch.object(presence, "time", clock), \
                mock.patch.object(presence.people, "observe"), mock.patch.object(presence.people, "reminders", return_value=[]), \
                mock.patch("agenti.people.welcome.welcome", mock.AsyncMock()), mock.patch("tasks.background", lambda coro: coro.close()), \
                mock.patch("agenti.autonomy.engine.autonomy.on_event"):
            self.monitor._evaluate([person])

    def test_seen_again_at_home_is_not_welcomed_back(self):
        start = 1_000_000.0
        with mock.patch.object(home, "brain", ha("home", start - 86_400)):
            self.see(start)
            self.see(start + GREET_AGAIN_AFTER + 60)
        self.assertEqual(arrivals.recent(start + GREET_AGAIN_AFTER + 60), [])
        self.assertEqual(self.greets, [])

    def test_coming_back_with_the_phone_is_welcomed(self):
        start = 1_000_000.0
        with mock.patch.object(home, "brain", ha("home", start - 86_400)):
            self.see(start)
        with mock.patch.object(home, "brain", ha("home", start + 3_000)):
            self.see(start + 3_600)
        self.assertEqual([a["slug"] for a in arrivals.recent(start + 3_600)], ["nunzio-aprile"])
        self.assertEqual(len(self.greets), 1)

    def test_a_long_absence_at_home_gets_a_plain_greeting(self):
        start = 1_000_000.0
        with mock.patch.object(home, "brain", ha("home", start - 86_400)):
            self.see(start)
            self.see(start + 7 * 3600)
        self.assertEqual(arrivals.recent(start + 7 * 3600), [])
        self.assertEqual(len(self.greets), 1)


if __name__ == "__main__":
    unittest.main()
