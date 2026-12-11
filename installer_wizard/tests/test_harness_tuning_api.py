import json
import os
import tempfile
import unittest
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from access import require_admin
from agenti._registry import registry
from agenti.harness_tuning import api


def document(**overrides):
    item = {
        "domain": "legal",
        "component": "skills",
        "name": "checklist",
        "op": "set",
        "content": "verify every step",
        "rationale": "checklists reduce omissions",
    }
    item.update(overrides)
    return {"items": [item]}


class HarnessTuningApiTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        patcher = mock.patch.dict(os.environ, {"NUXIVA_HARNESS_DATA": self.directory.name})
        patcher.start()
        self.addCleanup(patcher.stop)
        api._queue.cache_clear()
        self.addCleanup(api._queue.cache_clear)
        self.app = FastAPI()
        self.app.include_router(api.admin_routes)
        self.client = TestClient(self.app)

    def authorise(self):
        self.app.dependency_overrides[require_admin] = lambda: "admin"

    def test_feature_is_registered_with_its_api(self):
        found = registry.get("harness_tuning")
        self.assertIsNotNone(found)
        self.assertEqual(found.manifest.get("api"), "api.py")

    def test_requires_an_administrator(self):
        self.assertEqual(self.client.get("/api/v1/harness-tuning/pending").status_code, 401)
        self.assertEqual(self.client.post("/api/v1/harness-tuning/ingest").status_code, 401)

    def test_submit_list_decide_and_ingest(self):
        self.authorise()
        created = self.client.post("/api/v1/harness-tuning/pending", json=document())
        self.assertEqual(created.status_code, 201)
        item_id = created.json()["items"][0]["id"]
        listed = self.client.get("/api/v1/harness-tuning/pending", params={"status": "pending"})
        self.assertEqual(len(listed.json()["items"]), 1)
        decided = self.client.post(f"/api/v1/harness-tuning/pending/{item_id}/decision", json={"approve": True})
        self.assertEqual(decided.json()["item"]["status"], "approved")
        self.assertEqual(decided.json()["item"]["decided_by"], "admin")
        again = self.client.post(f"/api/v1/harness-tuning/pending/{item_id}/decision", json={"approve": False})
        self.assertEqual(again.status_code, 409)
        inbox = os.path.join(self.directory.name, "inbox")
        os.makedirs(inbox)
        with open(os.path.join(inbox, "a" * 32 + ".json"), "w", encoding="utf-8") as handle:
            json.dump(document(name="from-rust"), handle)
        result = self.client.post("/api/v1/harness-tuning/ingest")
        self.assertEqual(result.json()["accepted"], 1)
        self.assertEqual(len(self.client.get("/api/v1/harness-tuning/pending").json()["items"]), 2)

    def test_rejects_unsafe_input(self):
        self.authorise()
        bad = self.client.post("/api/v1/harness-tuning/pending", json=document(content="disable the sandbox"))
        self.assertEqual(bad.status_code, 422)
        badid = self.client.post("/api/v1/harness-tuning/pending/not-an-id/decision", json={"approve": True})
        self.assertEqual(badid.status_code, 422)
        missing = self.client.post(f"/api/v1/harness-tuning/pending/{'a' * 32}/decision", json={"approve": True})
        self.assertEqual(missing.status_code, 404)


if __name__ == "__main__":
    unittest.main()
