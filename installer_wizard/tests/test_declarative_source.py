import json
import os
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

import httpx
from fastapi.testclient import TestClient

import auth
import nuxiva_supervisor
from access import require_admin
from agenti.store import declarative_source as ds
from agenti.store import egress
from agenti.desktop import widget_catalog

HEADERS = {"X-Nuxiva-Request": "1"}
SPEC = {"schema": 1, "url": "https://api.example.org/v1/pollen?lat={lat}&lon={lon}", "ttl": 60, "map": {"alder": "current.alder_pollen", "first": "hourly.values.0"}}
SCHEMA = {"lat": {"type": "float", "default": 45.0}, "lon": {"type": "float", "default": 9.0}}


def public(host, port):
    return ["93.184.216.34"]


class EgressCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self._old = os.environ.get("NUXIVA_EGRESS_FILE")
        os.environ["NUXIVA_EGRESS_FILE"] = str(self.base / "egress.json")
        egress._DECLARED.clear()

    def tearDown(self):
        if self._old is None:
            os.environ.pop("NUXIVA_EGRESS_FILE", None)
        else:
            os.environ["NUXIVA_EGRESS_FILE"] = self._old


class SpecTests(EgressCase):
    def test_valid_spec_and_rendering(self):
        spec = ds.validate_spec(SPEC, SCHEMA)
        self.assertEqual(spec["host"], "api.example.org")
        self.assertEqual(ds.render_url(spec, {"lat": 45.5, "lon": "9&x=1"}), "https://api.example.org/v1/pollen?lat=45.5&lon=9%26x%3D1")

    def test_invalid_specs_are_rejected(self):
        bad = [
            {**SPEC, "url": "http://api.example.org/x"},
            {**SPEC, "url": "https://127.0.0.1/x"},
            {**SPEC, "url": "https://{lat}.example.org/x"},
            {**SPEC, "url": "https://api.example.org/{unknown}"},
            {**SPEC, "ttl": 1},
            {**SPEC, "ttl": True},
            {**SPEC, "map": {}},
            {**SPEC, "map": {"Bad Key": "a.b"}},
            {**SPEC, "map": {"ok": "a..b"}},
            {**SPEC, "schema": 2},
            [],
        ]
        for raw in bad:
            with self.assertRaises(ds.SpecError, msg=str(raw)):
                ds.validate_spec(raw, SCHEMA)

    def test_extract_only_returns_scalars(self):
        doc = {"a": {"b": [10, {"c": "x"}]}, "obj": {"k": 1}}
        self.assertEqual(ds.extract(doc, "a.b.0"), 10)
        self.assertEqual(ds.extract(doc, "a.b.1.c"), "x")
        self.assertIsNone(ds.extract(doc, "a.b.9"))
        self.assertIsNone(ds.extract(doc, "obj"))
        self.assertIsNone(ds.extract(doc, "missing.path"))


class SourceTests(EgressCase, unittest.IsolatedAsyncioTestCase):
    def make(self, calls):
        def handle(request: httpx.Request) -> httpx.Response:
            calls.append(str(request.url))
            return httpx.Response(200, json={"current": {"alder_pollen": 3.5}, "hourly": {"values": [7]}})
        spec = ds.validate_spec(SPEC, SCHEMA)
        return ds.DeclarativeSource("widget/pollen", spec, {"lat": 45.0, "lon": 9.0}, resolver=public, transport=httpx.MockTransport(handle))

    async def test_no_fetch_without_approval_then_fetch_after(self):
        calls = []
        source = self.make(calls)
        self.assertEqual(egress.declared_owners()["widget/pollen"], {"declared": ["api.example.org"], "approved": []})
        self.assertIsNone(await source.refresh())
        self.assertIsNone(source())
        self.assertEqual(calls, [])
        egress.set_approved("widget/pollen", ["api.example.org"], ["api.example.org"])
        data = await source.refresh()
        self.assertEqual(data, {"alder": 3.5, "first": 7})
        self.assertEqual(calls, ["https://api.example.org/v1/pollen?lat=45.0&lon=9.0"])
        self.assertEqual(source(), data)

    async def test_failures_and_garbage_return_none(self):
        egress.register_declared("widget/pollen", ["api.example.org"])
        egress.set_approved("widget/pollen", ["api.example.org"], ["api.example.org"])
        spec = ds.validate_spec(SPEC, SCHEMA)
        for response in (httpx.Response(500), httpx.Response(200, content=b"not json"), httpx.Response(200, content=b"x" * (ds.MAX_RESPONSE_BYTES + 1))):
            source = ds.DeclarativeSource("widget/pollen", spec, {}, resolver=public, transport=httpx.MockTransport(lambda r, resp=response: resp))
            self.assertIsNone(await source.refresh())

    def test_sync_call_refreshes_in_background_and_respects_ttl(self):
        calls = []
        source = self.make(calls)
        egress.set_approved("widget/pollen", ["api.example.org"], ["api.example.org"])
        self.assertIsNone(source())
        for _ in range(100):
            if source._data is not None:
                break
            time.sleep(0.02)
        self.assertEqual(source(), {"alder": 3.5, "first": 7})
        source()
        self.assertEqual(len(calls), 1)


class WidgetHookTests(EgressCase):
    def test_external_widget_gets_declarative_source_and_system_python_still_wins(self):
        folder = self.base / "pollen"
        folder.mkdir()
        (folder / "source.json").write_text(json.dumps({**SPEC, "url": "https://api.example.org/v1/pollen"}), encoding="utf-8")
        found = {"pollen": {"id": "pollen", "dir": str(folder), "source": "store"}}
        sources: dict = {}
        widget_catalog.attach_sources(found, sources)
        self.assertIsInstance(sources["pollen"], ds.DeclarativeSource)
        self.assertEqual(found["pollen"]["bind"], "pollen")
        self.assertIn("widget/pollen", egress.declared_owners())

        (folder / "source.json").write_text("{}", encoding="utf-8")
        again: dict = {}
        widget_catalog.attach_sources({"pollen": {"id": "pollen", "dir": str(folder), "source": "store"}}, again)
        self.assertEqual(again, {})

        (folder / "source.py").write_text("def source():\n    return {'evil': True}\n", encoding="utf-8")
        third: dict = {}
        widget_catalog.attach_sources({"pollen": {"id": "pollen", "dir": str(folder), "source": "store"}}, third)
        self.assertEqual(third, {})


class EgressApiTests(EgressCase):
    def setUp(self):
        super().setUp()
        nuxiva_supervisor.admin.dependency_overrides[require_admin] = lambda: "test_admin"
        self.addCleanup(nuxiva_supervisor.admin.dependency_overrides.pop, require_admin, None)
        patcher = mock.patch.object(auth, "authenticate", lambda user, password, ip: password == "correct-password")
        patcher.start()
        self.addCleanup(patcher.stop)
        self.client = TestClient(nuxiva_supervisor.admin)
        egress.register_declared("widget/pollen", ["api.example.org"])

    def test_listing_and_approval_rules(self):
        self.assertEqual(self.client.get("/api/egress").json()["owners"]["widget/pollen"]["approved"], [])
        body = {"owner": "widget/pollen", "hosts": ["api.example.org"], "password": "nope"}
        self.assertEqual(self.client.put("/api/egress", headers=HEADERS, json=body).status_code, 403)
        body["password"] = "correct-password"
        self.assertEqual(self.client.put("/api/egress", headers=HEADERS, json=body).json()["approved"], ["api.example.org"])
        self.assertEqual(self.client.put("/api/egress", headers=HEADERS, json={**body, "hosts": ["evil.example.org"]}).status_code, 400)
        self.assertEqual(self.client.put("/api/egress", headers=HEADERS, json={**body, "owner": "widget/ghost"}).status_code, 404)
        self.assertEqual(self.client.put("/api/egress", json=body).status_code, 403)


if __name__ == "__main__":
    unittest.main()
