import asyncio
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import httpx

from agenti.agent import registry
from agenti.marketing import networks
from agenti.marketing.tools import social_tools
from agenti.outbound_approvals import delivery

REAL_BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-social"


def run(coro):
    return asyncio.run(coro)


def client_with(handler):
    real = httpx.AsyncClient

    def factory(*args, **kwargs):
        kwargs["transport"] = httpx.MockTransport(handler)
        return real(*args, **kwargs)

    return mock.patch.object(networks.httpx, "AsyncClient", factory)


class FacetTest(unittest.TestCase):
    def test_links_and_tags_use_utf8_byte_offsets(self):
        text = "Città nuova https://nuxiva.example/a#b #Rust"
        found = networks.facets(text)
        link = next(f for f in found if f["features"][0]["$type"].endswith("#link"))
        tag = next(f for f in found if f["features"][0]["$type"].endswith("#tag"))
        raw = text.encode("utf-8")
        self.assertEqual(raw[link["index"]["byteStart"]:link["index"]["byteEnd"]].decode(), "https://nuxiva.example/a#b")
        self.assertEqual(raw[tag["index"]["byteStart"]:tag["index"]["byteEnd"]].decode(), "#Rust")
        self.assertEqual(len(found), 2)


class PublishingTest(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.object(networks, "check", mock.AsyncMock())
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_mastodon_thread_replies_in_chain(self):
        calls = []

        def handler(request):
            body = json.loads(request.content)
            calls.append((request.headers["authorization"], body))
            return httpx.Response(200, json={"id": str(len(calls)), "url": f"https://social.example/@n/{len(calls)}"})

        env = {"NUXIVA_MASTODON_URL": "https://social.example", "NUXIVA_MASTODON_TOKEN": "tok"}
        with mock.patch.dict(os.environ, env), client_with(handler):
            result = run(delivery.deliver_social("mastodon", {"posts": ["uno 1/2", "due 2/2"]}))
        self.assertEqual(result["status"], "success")
        self.assertEqual(calls[0][0], "Bearer tok")
        self.assertNotIn("in_reply_to_id", calls[0][1])
        self.assertEqual(calls[1][1]["in_reply_to_id"], "1")

    def test_bluesky_thread_keeps_root_and_parent(self):
        records = []

        def handler(request):
            if request.url.path.endswith("createSession"):
                return httpx.Response(200, json={"accessJwt": "jwt", "did": "did:plc:abc", "handle": "nuxiva.example"})
            record = json.loads(request.content)["record"]
            records.append(record)
            return httpx.Response(200, json={"uri": f"at://did:plc:abc/app.bsky.feed.post/{len(records)}", "cid": f"cid{len(records)}"})

        env = {"NUXIVA_BLUESKY_HANDLE": "nuxiva.example", "NUXIVA_BLUESKY_APP_PASSWORD": "pw"}
        with mock.patch.dict(os.environ, env), client_with(handler):
            result = run(delivery.deliver_social("bluesky", {"posts": ["a #Rust", "b", "c"]}))
        self.assertEqual(result["links"][0], "https://bsky.app/profile/nuxiva.example/post/1")
        self.assertNotIn("reply", records[0])
        self.assertEqual(records[2]["reply"]["root"]["cid"], "cid1")
        self.assertEqual(records[2]["reply"]["parent"]["cid"], "cid2")
        self.assertEqual(records[0]["facets"][0]["features"][0]["tag"], "Rust")

    def test_missing_credentials_and_unknown_networks(self):
        with mock.patch.dict(os.environ, {"NUXIVA_MASTODON_URL": "", "NUXIVA_MASTODON_TOKEN": ""}):
            self.assertEqual(run(delivery.deliver_social("mastodon", {"posts": ["x"]}))["status"], "not_configured")
        self.assertEqual(run(delivery.deliver_social("instagram", {"posts": ["x"]}))["reason"], "instagram_publishing_not_available")
        self.assertEqual(run(delivery.deliver_social("mastodon", {"posts": []}))["reason"], "invalid_posts")

    def test_rejections_are_reported(self):
        env = {"NUXIVA_MASTODON_URL": "https://social.example", "NUXIVA_MASTODON_TOKEN": "tok"}
        with mock.patch.dict(os.environ, env), client_with(lambda r: httpx.Response(401, json={})):
            self.assertEqual(run(delivery.deliver_social("mastodon", {"posts": ["x"]}))["reason"], "mastodon_rejected")


class ToolsTest(unittest.TestCase):
    def test_tools_are_registered(self):
        for name in ("social_prepare", "social_plan", "social_publish"):
            self.assertEqual(registry.TOOLS[name]["agent"], "marketing")

    def test_unknown_platform_is_explained(self):
        self.assertIn("Indica almeno un social", run(social_tools.social_prepare("ciao", "myspace")))


@unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-social non compilato")
class EngineTest(unittest.TestCase):
    def setUp(self):
        patcher = mock.patch.dict(os.environ, {"NUXIVA_SOCIAL_BIN": str(REAL_BIN)})
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_prepare_splits_long_text_for_x(self):
        text = run(social_tools.social_prepare("Frase di prova piuttosto lunga. " * 30, "twitter, linkedin", "open source"))
        self.assertIn("[x]", text)
        self.assertIn("diviso in thread", text)
        self.assertIn("#OpenSource", text)

    def test_plan_lists_entries(self):
        text = run(social_tools.social_plan("2026-12-14", 7, "linkedin:2, bluesky:3", "Lancio\nTutorial"))
        self.assertIn("Piano editoriale (5 uscite)", text)

    def test_publish_only_queues(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.dict(os.environ, {"NUXIVA_OUTBOUND_DATA": folder, "NUXIVA_SECRET_KEY": "k" * 64}):
            from agenti.outbound_approvals import api

            api._queue.cache_clear()
            text = run(social_tools.social_publish("Nuova versione disponibile!", "bluesky", "nuxiva"))
            items = api._queue().list(None)
            api._queue.cache_clear()
        self.assertIn("in attesa di approvazione", text)
        self.assertEqual(items[0].target, "bluesky")
        self.assertEqual(items[0].payload["posts"], ["Nuova versione disponibile!\n\n#Nuxiva"])
