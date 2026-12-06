import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import httpx

from agenti.people import focus, social
from agenti.people.schema import FIELD_INDEX

WIDGET = Path(__file__).resolve().parents[1] / "agenti" / "percezione" / "people" / "widget" / "social_stats"


class TargetTest(unittest.TestCase):
    def test_targets_are_validated(self):
        self.assertEqual(social.clean_target("github", "https://github.com/AprileNunzio/Nuxiva/"), "AprileNunzio/Nuxiva")
        self.assertEqual(social.clean_target("github", "a/b c"), "")
        self.assertEqual(social.clean_target("github", "../etc/passwd"), "")
        self.assertEqual(social.clean_target("x", "@nuxiva_it"), "nuxiva_it")
        self.assertEqual(social.clean_target("x", "way_too_long_username_here"), "")
        self.assertEqual(social.clean_target("facebook", "12345678901"), "12345678901")
        self.assertEqual(social.clean_target("instagram", "abc"), "")
        self.assertEqual(social.clean_target("tiktok", "x"), "")

    def test_accounts_skip_paused_and_duplicates(self):
        profile = {"social_accounts": [{"network": "github", "target": "a/b"}, {"network": "github", "target": "A/B"},
                                       {"network": "x", "target": "nuxiva", "paused": True}, {"network": "x", "target": "bad name"}]}
        self.assertEqual([a["key"] for a in social.accounts(profile)], ["github:a/b"])

    def test_schema_has_social_fields(self):
        self.assertIn("social_enabled", FIELD_INDEX)
        self.assertEqual(FIELD_INDEX["social_accounts"][0], "social")


class FetchTest(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        social._entries.clear()
        social._inflight.clear()
        social._loaded = True
        self.tmp = tempfile.mkdtemp()
        patcher = mock.patch.object(social, "STATS_FILE", Path(self.tmp) / "social_stats.json")
        patcher.start()
        self.addCleanup(patcher.stop)

    def _client(self, handler):
        transport = httpx.MockTransport(handler)
        real = httpx.AsyncClient
        return mock.patch.object(social.httpx, "AsyncClient", lambda **kw: real(transport=transport, **{k: v for k, v in kw.items() if k != "transport"}))

    async def test_github_stars_without_token(self):
        seen = {}

        def handler(request):
            seen["auth"] = request.headers.get("authorization")
            return httpx.Response(200, json={"stargazers_count": 42, "full_name": "A/B", "forks_count": 3, "subscribers_count": 5, "open_issues_count": 1}, headers={"etag": '"x"'})

        with self._client(handler), mock.patch.object(social, "env_get", return_value=""):
            await social._fetch("github:a/b", "github", "a/b")
        entry = social._entries["github:a/b"]
        self.assertEqual((entry["value"], entry["state"], entry["label"]), (42, "ok", "A/B"))
        self.assertEqual(entry["extra"], {"forks": 3, "watchers": 5, "issues": 1})
        self.assertIsNone(seen["auth"])
        self.assertTrue(json.loads(social.STATS_FILE.read_text())["github:a/b"]["value"] == 42)

    async def test_missing_key_is_reported_without_request(self):
        def handler(request):
            raise AssertionError("no request expected")

        with self._client(handler), mock.patch.object(social, "env_get", return_value=""):
            await social._fetch("x:nuxiva", "x", "nuxiva")
        self.assertEqual(social._entries["x:nuxiva"]["state"], "needs_key")

    async def test_instagram_token_goes_in_header_only(self):
        seen = {}

        def handler(request):
            seen["url"], seen["auth"] = str(request.url), request.headers.get("authorization")
            return httpx.Response(200, json={"followers_count": 1200, "username": "nuxiva"})

        with self._client(handler), mock.patch.object(social, "env_get", return_value="tok123"):
            await social._fetch("instagram:123456", "instagram", "123456")
        self.assertNotIn("tok123", seen["url"])
        self.assertEqual(seen["auth"], "Bearer tok123")
        self.assertEqual(social._entries["instagram:123456"]["value"], 1200)

    async def test_rate_limit_backs_off_and_keeps_value(self):
        social._entry("github:a/b").update(value=10, state="ok")
        handler = lambda request: httpx.Response(403, headers={"x-ratelimit-remaining": "0", "retry-after": "1200"})
        with self._client(handler), mock.patch.object(social, "env_get", return_value=""):
            await social._fetch("github:a/b", "github", "a/b")
        entry = social._entries["github:a/b"]
        self.assertEqual((entry["state"], entry["value"]), ("limited", 10))
        self.assertGreater(entry["next"] - entry["at"], 0)

    async def test_snapshot_requires_consent(self):
        profile = {"social_enabled": False, "social_accounts": [{"network": "github", "target": "a/b"}]}
        with mock.patch.object(social.people, "load", return_value=profile):
            self.assertEqual(social.snapshot("ana"), [])
        profile["social_enabled"] = True
        with mock.patch.object(social.people, "load", return_value=profile), mock.patch.object(social, "background", lambda coro: coro.close()):
            rows = social.snapshot("ana", 1.0)
        self.assertEqual([(r["network"], r["state"], r["value"]) for r in rows], [("github", "loading", None)])


class WidgetFilesTest(unittest.TestCase):
    def test_widget_is_conformant(self):
        from agenti import _widget_check
        self.assertEqual(_widget_check.inspect(WIDGET), [])

    def test_source_registered(self):
        from agenti.desktop.sources import SOURCES
        self.assertIs(SOURCES["person_social"].__name__ == "person_social", True)
        self.assertTrue(callable(focus.social_card))


if __name__ == "__main__":
    unittest.main()
