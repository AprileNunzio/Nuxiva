import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.serverops import keystore as ks, learn

SOURCES = [{"title": "Guida WireGuard", "url": "https://docs.example/wg", "domain": "docs.example", "reliability": "alta", "published": None,
            "excerpt": "La porta predefinita di WireGuard è 51820 UDP.", "score": 0.9}]


async def fake_research(query, days=0, limit=5):
    return {"status": "ok", "sources": SOURCES, "errors": []}


@unittest.skipUnless(ks.available(), "modulo nativo non compilato")
class LearnCase(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        patcher = mock.patch.object(learn, "ROOT", Path(tmp.name) / "playbooks")
        patcher.start()
        self.addCleanup(patcher.stop)
        self.calls = 0

    async def think(self, prompt):
        self.calls += 1
        return {"deliverable": "1. installa wireguard 2. apri la porta 51820", "claims": [{"text": "porta 51820", "source": 1}, {"text": "porta 9999", "source": 1}],
                "assumptions": ["router con SSH"], "missing_data": ["modello"], "needs_human": [], "files": []}

    async def test_unknown_job_is_studied_with_verified_claims_and_kept(self):
        with mock.patch("agenti.research.service.research", fake_research):
            out = await learn.study("configurare una VPN wireguard sul router", "rete_router", self.think)
        self.assertEqual(out["origin"], "studied")
        self.assertEqual(out["status"], "anchored")
        self.assertEqual(len(out["claims"]), 1)
        self.assertTrue(out["review_required"])
        self.assertEqual(len(learn.playbooks()), 1)

    async def test_second_request_reuses_the_playbook_without_thinking(self):
        with mock.patch("agenti.research.service.research", fake_research):
            await learn.study("configurare una VPN wireguard sul router", "rete_router", self.think)
            again = await learn.study("configura la VPN wireguard del router", "rete_router", self.think)
        self.assertEqual(again["origin"], "known")
        self.assertEqual(self.calls, 1)
        self.assertEqual(again["uses"], 1)

    async def test_unrelated_topic_is_studied_again(self):
        with mock.patch("agenti.research.service.research", fake_research):
            await learn.study("configurare una VPN wireguard sul router", "rete_router", self.think)
            other = await learn.study("pianificare il backup cifrato del database", "sicurezza_backup", self.think)
        self.assertEqual(other["origin"], "studied")
        self.assertEqual(self.calls, 2)

    async def test_secrets_never_reach_the_playbook(self):
        with mock.patch("agenti.research.service.research", fake_research):
            out = await learn.study("configura il router con password=Hunter2xyz e VPN", "rete_router", self.think)
        self.assertNotIn("Hunter2xyz", str(out))
        self.assertNotIn("Hunter2xyz", "".join(p.read_text() for p in learn.ROOT.glob("*.json")))

    async def test_invalid_input_is_refused(self):
        with self.assertRaises(ValueError):
            await learn.study("ab", "rete_router", self.think)
        with self.assertRaises(ValueError):
            await learn.study("un argomento valido", "inesistente", self.think)

    def test_ask_team_posts_to_the_ceo(self):
        posted = []
        fake = mock.Mock()
        fake.post = lambda *a: posted.append(a)
        with mock.patch("agenti.team.board.board", fake):
            out = learn.ask_team("serve aiuto per configurare un tunnel")
        self.assertEqual(out["to"], "ceo")
        self.assertEqual(posted[0][1], "ceo")


@unittest.skipUnless(ks.available(), "modulo nativo non compilato")
class Native(unittest.TestCase):
    def test_native_is_loaded_for_redaction(self):
        self.assertNotIn("abc123", learn.clean_topic("password=abc123 e altro"))


if __name__ == "__main__":
    unittest.main()
