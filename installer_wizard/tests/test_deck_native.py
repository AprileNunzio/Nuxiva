import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import native_core

from agenti.desktop import manifest
from agenti.desktop.deck import forget_stage, service, signals
from agenti.desktop.desk import Desk

READY = native_core.symbol("deck_decide") is not None


def widget(root: Path, wid: str, **extra) -> None:
    folder = root / wid
    folder.mkdir()
    (folder / "widget.js").write_text("NuxivaDesk.register('x', {render() {}});", encoding="utf-8")
    (folder / "widget.json").write_text(json.dumps({"id": wid, "name": wid, "intents": [wid], **extra}), encoding="utf-8")


class SignalTests(unittest.TestCase):

    def test_entities_are_fingerprints_of_identity_values_only(self):
        found = signals.entities({"location": "Napoli", "title": "Meteo", "days": [{"place": "  napoli "}]})
        self.assertEqual(len(found), 1)
        self.assertEqual(next(iter(found.values())), "napoli")

    def test_mentioned_matches_whole_words(self):
        known = signals.entities({"city": "Roma"})
        self.assertEqual(len(signals.mentioned(known, "e a Roma domani?")), 1)
        self.assertEqual(signals.mentioned(known, "Romano pensa"), [])


@unittest.skipUnless(READY, "modulo nativo non disponibile")
class DeckStagingTests(unittest.TestCase):

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        widget(self.root, "meteo", category="info", panel_type="forecast")
        widget(self.root, "aria", category="info", panel_type="air")
        widget(self.root, "timer", category="personal", panel_type="timer")
        widget(self.root, "tv", standalone=True, size="full", exclusive="video")
        from agenti.desktop import desk as desk_module
        for patch in (mock.patch.object(desk_module, "SYSTEM_DIR", self.root), mock.patch.object(desk_module, "USER_DIR", self.root / "none"),
                      mock.patch.object(desk_module, "STATE_FILE", self.root / "state.json"), mock.patch.object(desk_module, "NOVELTY_FILE", self.root / "nov.json")):
            patch.start()
            self.addCleanup(patch.stop)
        self.desk = Desk()
        self.desk.scan()
        forget_stage()
        self.addCleanup(forget_stage)

    def open_weather(self, place="Napoli"):
        ui = {"mode": "focus", "title": f"Meteo {place}", "panels": [{"type": "forecast", "data": {"location": place}}]}
        return self.desk.on_intent("meteo", ui, client_id="c1", text="che tempo fa")

    def age(self, seconds):
        for inst in self.desk.instances.values():
            inst["opened_at"] -= seconds
        for entry in service._stage.values():
            entry["at"] -= seconds

    def test_unrelated_question_closes_weather_and_answer_stays_visible(self):
        self.open_weather()
        self.desk.instances["meteo"]["fullscreen"] = True
        self.age(300)
        staging = self.desk.on_intent("", {"mode": "face"}, client_id="c1", text="quanto fa due più due")
        self.assertNotIn("meteo", self.desk.instances)
        self.assertEqual(staging["answer"], "caption")
        self.assertEqual(staging["stage"], "close")

    def test_same_place_followup_keeps_weather_beside_the_answer(self):
        self.open_weather()
        self.desk.instances["meteo"]["fullscreen"] = True
        staging = self.desk.on_intent("", {"mode": "face"}, client_id="c1", text="e domani a Napoli piove?")
        self.assertIn("meteo", self.desk.instances)
        self.assertFalse(self.desk.instances["meteo"]["fullscreen"])
        self.assertEqual(staging["answer"], "overlay")
        self.assertEqual(staging["stage"], "pair")

    def test_related_widget_is_paired_and_unrelated_one_replaces(self):
        self.open_weather()
        ui = {"mode": "focus", "title": "Aria", "panels": [{"type": "air", "data": {"location": "Napoli"}}]}
        staging = self.desk.on_intent("aria", ui, client_id="c1", text="com'è l'aria a Napoli")
        self.assertIn("meteo", self.desk.instances)
        self.assertIn("aria", self.desk.instances)
        self.assertEqual(staging["layout"], "split")
        other = {"mode": "focus", "title": "Timer", "panels": [{"type": "timer", "data": {"name": "pasta"}}]}
        self.age(300)
        staging = self.desk.on_intent("timer", other, client_id="c1", text="timer pasta")
        self.assertNotIn("meteo", self.desk.instances)
        self.assertNotIn("aria", self.desk.instances)
        self.assertIn("timer", self.desk.instances)
        self.assertEqual(staging["layout"], "solo")

    def test_media_in_full_screen_is_never_closed(self):
        self.desk.show("tv", {}, key="tv", fullscreen=True)
        staging = self.desk.on_intent("", {"mode": "face"}, client_id="c1", text="che ore sono")
        self.assertTrue(self.desk.instances["tv"]["fullscreen"])
        self.assertEqual(staging["answer"], "overlay")

    def test_without_native_engine_falls_back_to_classic_close(self):
        self.open_weather()
        with mock.patch("agenti.desktop.deck.engine.native_core.symbol", return_value=None):
            self.desk.on_intent("", {"mode": "face"}, client_id="c1", text="ciao")
        self.assertNotIn("meteo", self.desk.instances)
