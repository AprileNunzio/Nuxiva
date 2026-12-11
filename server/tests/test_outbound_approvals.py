import asyncio
import json
import os
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from server.config.env import settings
from server.core.security_guard.rbac_controller import require_rbac_admin
from server.features.outbound_approvals import executors, outbound_approvals_controller as controller, service
from server.features.outbound_approvals.models import Channel, OutboundRequest, Status
from server.features.outbound_approvals.store import (
    InvalidTransitionError,
    OutboundQueue,
    QueueError,
    TamperedError,
)

SECRET = "s" * 64


class Clock:
    def __init__(self):
        self.now = datetime(2026, 12, 11, 8, 0, tzinfo=timezone.utc)

    def __call__(self):
        return self.now


def request(**overrides):
    values = {"channel": Channel.TELEGRAM, "target": "@canale", "summary": "Post", "payload": {"text": "ciao"}}
    values.update(overrides)
    return OutboundRequest(**values)


class QueueTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.path = os.path.join(self.dir.name, "queue.json")
        self.clock = Clock()
        self.queue = OutboundQueue(self.path, lambda: SECRET, self.clock)

    def test_lifecycle_executes_once(self):
        item = self.queue.submit(request())
        self.assertEqual(item.status, Status.PENDING)
        self.queue.decide(item.id, True, "admin")
        self.queue.claim(item.id)
        with self.assertRaises(InvalidTransitionError):
            self.queue.claim(item.id)
        done = self.queue.finish(item.id, True, {"status": "success"})
        self.assertEqual(done.status, Status.EXECUTED)
        with self.assertRaises(InvalidTransitionError):
            self.queue.decide(item.id, True, "admin")
        self.assertEqual(os.stat(self.path).st_mode & 0o777, 0o600)

    def test_rejected_never_runs(self):
        item = self.queue.submit(request())
        self.queue.decide(item.id, False, "admin")
        with self.assertRaises(InvalidTransitionError):
            self.queue.claim(item.id)

    def test_expired_items_cannot_be_approved(self):
        item = self.queue.submit(request())
        self.clock.now += timedelta(hours=25)
        self.assertEqual(self.queue.get(item.id).status, Status.EXPIRED)
        with self.assertRaises(InvalidTransitionError):
            self.queue.decide(item.id, True, "admin")

    def test_tampered_payload_is_detected(self):
        self.queue.submit(request())
        with open(self.path, encoding="utf-8") as handle:
            raw = json.load(handle)
        raw[0]["payload"]["text"] = "messaggio diverso"
        with open(self.path, "w", encoding="utf-8") as handle:
            json.dump(raw, handle)
        with self.assertRaises(TamperedError):
            self.queue.list()

    def test_forged_approval_is_detected(self):
        self.queue.submit(request())
        with open(self.path, encoding="utf-8") as handle:
            raw = json.load(handle)
        raw[0]["status"] = "approved"
        with open(self.path, "w", encoding="utf-8") as handle:
            json.dump(raw, handle)
        with self.assertRaises(TamperedError):
            self.queue.list()

    def test_weak_secret_refused(self):
        queue = OutboundQueue(self.path, lambda: "0" * 64, self.clock)
        with self.assertRaises(QueueError):
            queue.submit(request())

    def test_payload_size_is_bounded(self):
        with self.assertRaises(ValueError):
            request(payload={"text": "x" * 40000})


class ServiceAndControllerTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.patch = mock.patch.multiple(settings, DATA_DIR=self.dir.name, NUXIVA_SECRET_KEY=SECRET)
        self.patch.start()
        self.addCleanup(self.patch.stop)
        service.get_outbound_queue.cache_clear()
        self.addCleanup(service.get_outbound_queue.cache_clear)
        executors.reset()
        self.addCleanup(executors.reset)
        app = FastAPI()
        app.include_router(controller.outbound_approvals_router)
        app.dependency_overrides[require_rbac_admin] = lambda: "admin"
        self.client = TestClient(app)

    def test_request_then_approve_runs_executor_once(self):
        calls = []

        async def fake(target, payload):
            calls.append((target, payload))
            return {"status": "success", "performed": True}

        executors.register(Channel.TELEGRAM, fake)
        pending = service.request_approval(Channel.TELEGRAM, "@c", "Post", {"text": "ciao"})
        self.assertEqual(pending["status"], "pending_approval")
        self.assertIs(pending["performed"], False)
        listed = self.client.get("/outbound-approvals/items", params={"status": "pending"}).json()["items"]
        self.assertEqual([i["id"] for i in listed], [pending["approval_id"]])
        self.assertNotIn("seal", listed[0])
        url = f"/outbound-approvals/items/{pending['approval_id']}/decision"
        done = self.client.post(url, json={"approve": True}).json()["item"]
        self.assertEqual(done["status"], "executed")
        self.assertEqual(calls, [("@c", {"text": "ciao"})])
        self.assertEqual(self.client.post(url, json={"approve": True}).status_code, 409)
        self.assertEqual(len(calls), 1)

    def test_unconfigured_channel_fails_honestly(self):
        pending = service.request_approval(Channel.EMAIL, "a@b.c", "Email", {"subject": "s"})
        url = f"/outbound-approvals/items/{pending['approval_id']}/decision"
        done = self.client.post(url, json={"approve": True}).json()["item"]
        self.assertEqual(done["status"], "failed")
        self.assertEqual(done["result"]["status"], "not_configured")

    def test_executor_crash_is_recorded(self):
        async def boom(target, payload):
            raise RuntimeError("down")

        executors.register(Channel.TELEGRAM, boom)
        pending = service.request_approval(Channel.TELEGRAM, "@c", "Post", {"text": "x"})
        item = asyncio.run(self._approve_and_run(pending["approval_id"]))
        self.assertEqual(item.status, Status.FAILED)

    async def _approve_and_run(self, item_id):
        queue = service.get_outbound_queue()
        queue.decide(item_id, True, "admin")
        return await service.execute_approved(queue, item_id)

    def test_rejection_and_bad_ids(self):
        pending = service.request_approval(Channel.TELEGRAM, "@c", "Post", {"text": "x"})
        url = f"/outbound-approvals/items/{pending['approval_id']}/decision"
        self.assertEqual(self.client.post(url, json={"approve": False}).json()["item"]["status"], "rejected")
        self.assertEqual(self.client.post("/outbound-approvals/items/zz/decision", json={"approve": True}).status_code, 422)
        missing = "/outbound-approvals/items/" + "a" * 32 + "/decision"
        self.assertEqual(self.client.post(missing, json={"approve": True}).status_code, 404)

    def test_queue_unavailable_is_honest(self):
        with mock.patch.object(settings, "NUXIVA_SECRET_KEY", "0" * 64):
            service.get_outbound_queue.cache_clear()
            result = service.request_approval(Channel.TELEGRAM, "@c", "Post", {"text": "x"})
        self.assertEqual(result["status"], "not_configured")
        self.assertIs(result["performed"], False)


if __name__ == "__main__":
    unittest.main()
