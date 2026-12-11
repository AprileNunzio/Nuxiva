import os
import tempfile
import unittest
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from access import require_admin
from agenti._registry import registry
from agenti.outbound_approvals import api
from server.features.outbound_approvals import executors
from server.features.outbound_approvals.models import Channel, OutboundRequest

SECRET = "k" * 64


class OutboundApprovalsApiTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        env = {"NUXIVA_OUTBOUND_DATA": self.directory.name, "NUXIVA_SECRET_KEY": SECRET}
        patcher = mock.patch.dict(os.environ, env)
        patcher.start()
        self.addCleanup(patcher.stop)
        api._queue.cache_clear()
        self.addCleanup(api._queue.cache_clear)
        executors.reset()
        self.addCleanup(executors.reset)
        self.app = FastAPI()
        self.app.include_router(api.admin_routes)
        self.client = TestClient(self.app)

    def submit(self):
        request = OutboundRequest(channel=Channel.TELEGRAM, target="@c", summary="Post", payload={"text": "ciao"})
        return api._queue().submit(request)

    def test_feature_is_registered_with_its_api(self):
        found = registry.get("outbound_approvals")
        self.assertIsNotNone(found)
        self.assertEqual(found.manifest.get("api"), "api.py")

    def test_requires_an_administrator(self):
        self.assertEqual(self.client.get("/api/v1/outbound-approvals/items").status_code, 401)
        url = f"/api/v1/outbound-approvals/items/{'a' * 32}/decision"
        self.assertEqual(self.client.post(url, json={"approve": True}).status_code, 401)

    def test_list_and_approve_executes_once(self):
        calls = []

        async def fake(target, payload):
            calls.append(target)
            return {"status": "success", "performed": True}

        executors.register(Channel.TELEGRAM, fake)
        self.app.dependency_overrides[require_admin] = lambda: "admin"
        item = self.submit()
        listed = self.client.get("/api/v1/outbound-approvals/items", params={"status": "pending"}).json()["items"]
        self.assertEqual([i["id"] for i in listed], [item.id])
        self.assertNotIn("seal", listed[0])
        url = f"/api/v1/outbound-approvals/items/{item.id}/decision"
        done = self.client.post(url, json={"approve": True}).json()["item"]
        self.assertEqual((done["status"], done["decided_by"]), ("executed", "admin"))
        self.assertEqual(self.client.post(url, json={"approve": True}).status_code, 409)
        self.assertEqual(calls, ["@c"])

    def test_bad_ids(self):
        self.app.dependency_overrides[require_admin] = lambda: "admin"
        bad = self.client.post("/api/v1/outbound-approvals/items/nope/decision", json={"approve": True})
        self.assertEqual(bad.status_code, 422)
        missing = self.client.post(f"/api/v1/outbound-approvals/items/{'b' * 32}/decision", json={"approve": True})
        self.assertEqual(missing.status_code, 404)


if __name__ == "__main__":
    unittest.main()


class RosterVisibilityTest(unittest.TestCase):
    def test_admin_queues_stay_out_of_the_team_prompt(self):
        from agenti.team import roster
        text = roster.team_text(True)
        self.assertNotIn("outbound_approvals", text)
        self.assertNotIn("harness_tuning", text)
