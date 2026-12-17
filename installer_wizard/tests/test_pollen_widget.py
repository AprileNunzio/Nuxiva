import json
import os
import tempfile
import unittest
from pathlib import Path

import httpx

from agenti import _widget_check
from agenti.desktop import widget_catalog
from agenti.store import egress
from agenti.store.declarative_source import DeclarativeSource

FOLDER = Path(__file__).resolve().parent.parent / "agenti" / "domotica" / "weather" / "widget" / "pollen"
DOCUMENT = {"current": {"time": "2026-04-01T10:00", "alder_pollen": 4.5, "birch_pollen": 62.0, "grass_pollen": None, "olive_pollen": 0.0}}


def public(host, port):
    return ["93.184.216.34"]


class PollenWidgetTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self._old = os.environ.get("NUXIVA_EGRESS_FILE")
        os.environ["NUXIVA_EGRESS_FILE"] = str(Path(self.tmp.name) / "egress.json")
        egress._DECLARED.clear()
        self.addCleanup(lambda: os.environ.pop("NUXIVA_EGRESS_FILE", None) if self._old is None else os.environ.__setitem__("NUXIVA_EGRESS_FILE", self._old))

    def manifest(self):
        m = json.loads((FOLDER / "widget.json").read_text(encoding="utf-8"))
        m["dir"] = str(FOLDER)
        m["source"] = "system"
        return m

    def test_widget_is_conformant(self):
        self.assertEqual(_widget_check.inspect(FOLDER), [])

    def test_bundled_widget_uses_declarative_source_gated_by_approval(self):
        source = widget_catalog._load_source(self.manifest())
        self.assertIsInstance(source, DeclarativeSource)
        self.assertEqual(source.owner, "widget/pollen")
        self.assertIsNone(source())
        declared = egress.declared_owners()["widget/pollen"]
        self.assertEqual(declared["declared"], ["air-quality-api.open-meteo.com"])
        self.assertEqual(declared["approved"], [])

    async def test_approved_fetch_maps_expected_fields(self):
        seen = []

        def handler(request):
            seen.append(str(request.url))
            return httpx.Response(200, json=DOCUMENT)

        source = widget_catalog._load_source(self.manifest())
        egress.set_approved("widget/pollen", ["air-quality-api.open-meteo.com"], ["air-quality-api.open-meteo.com"])
        source._resolver = public
        source._transport = httpx.MockTransport(handler)
        data = await source.refresh()
        self.assertEqual(data["birch"], 62.0)
        self.assertEqual(data["alder"], 4.5)
        self.assertIsNone(data["grass"])
        self.assertIn("latitude=41.9", seen[0])
        self.assertIn("longitude=12.5", seen[0])
