import asyncio
import unittest
from unittest import mock

from agenti.agent import commands as agent_cmd, registry
from agenti.maps import tools_place


class PlaceMapTest(unittest.TestCase):

    def test_place_is_found_and_presented_as_a_map(self):
        hit = [{"name": "Roma", "detail": "Lazio, Italia", "lat": 41.89, "lon": 12.48}]

        async def scenario():
            slot = registry.PRESENTED.set([])
            try:
                text = await tools_place.show_map("Roma")
                return text, registry.presented()
            finally:
                registry.PRESENTED.reset(slot)

        with mock.patch("agenti.location.locator.search", mock.AsyncMock(return_value=hit)):
            text, ui = asyncio.run(scenario())
        self.assertIn("Roma", text)
        self.assertEqual(ui["mode"], "focus")
        panel = ui["panels"][0]
        self.assertEqual(panel["type"], "placemap")
        self.assertEqual((panel["data"]["lat"], panel["data"]["lon"], panel["data"]["zoom"]), (41.89, 12.48, tools_place.ZOOM_CITY))

    def test_street_addresses_zoom_closer_and_unknown_places_are_reported(self):
        hit = [{"name": "Via Toledo", "detail": "Napoli", "lat": 40.84, "lon": 14.25}]

        async def scenario(query, found):
            slot = registry.PRESENTED.set([])
            try:
                with mock.patch("agenti.location.locator.search", mock.AsyncMock(return_value=found)):
                    return await tools_place.show_map(query), registry.presented()
            finally:
                registry.PRESENTED.reset(slot)

        _, ui = asyncio.run(scenario("via Toledo 10, Napoli", hit))
        self.assertEqual(ui["panels"][0]["data"]["zoom"], tools_place.ZOOM_STREET)
        text, ui = asyncio.run(scenario("posto inesistente", []))
        self.assertIn("non trovo", text)
        self.assertIsNone(ui)

    def test_agent_answer_returns_what_a_tool_presented(self):
        async def fake_run(_text):
            registry.present({"mode": "focus", "panels": [{"type": "placemap", "data": {}}]})
            return "mappa mostrata"

        with mock.patch.object(agent_cmd.agent, "run", fake_run), \
                mock.patch.object(agent_cmd, "_approvals", return_value=[]), \
                mock.patch.object(agent_cmd.agent, "has_pending", return_value=False):
            speech, ui = asyncio.run(agent_cmd.answer("mostrami la mappa di Roma"))
        self.assertEqual(speech, "mappa mostrata")
        self.assertEqual(ui["mode"], "focus")
        self.assertIsNone(registry.presented())

    def test_feature_tools_belong_to_their_feature_for_tool_selection(self):
        from agenti.team import roster
        with mock.patch.dict(registry.TOOLS["show_map"], {"feature": "maps"}),                 mock.patch.object(roster.control, "tool_owner", return_value=None):
            self.assertEqual(roster.owner("show_map"), "maps")
        with mock.patch.dict(registry.TOOLS["show_map"], {"feature": "maps", "agent": "esploratore"}),                 mock.patch.object(roster.control, "tool_owner", return_value=None):
            self.assertEqual(roster.owner("show_map"), "esploratore")

    def test_presenting_outside_an_agent_turn_is_ignored(self):
        self.assertFalse(registry.present({"mode": "focus"}))


if __name__ == "__main__":
    unittest.main()
