import json
import unittest
from unittest import mock

import native_core

from agenti.research import citations, snapshots

URL1 = "https://www.comune.roma.it/metro-c"
URL2 = "https://www.istat.it/inflazione"
RESULT = (f"RICERCA ONLINE del 30/11/2026 per «metro C»: 2 fonti.\n1. [alta · 29/11/2026] Metro C — comune.roma.it\n   estratto\n   {URL1}\n"
          f"2. [alta · 28/11/2026] Inflazione — istat.it\n   estratto\n   {URL2}")
NATIVE = native_core.symbol("cite_check") is not None


def steps():
    return [{"tool": "web_research", "args": {"question": "metro C"}, "result": RESULT}]


def fake(answer, texts_json):
    texts = json.loads(texts_json)
    found = [{"quote": "inventata di sana pianta", "index": None, "verdict": "not_found", "source": None}] if "inventata" in answer else []
    return json.dumps({"citations": found, "truncated": False, "sources": len(texts)})


class SnapshotTests(unittest.TestCase):
    def setUp(self):
        snapshots.clear()
        self.addCleanup(snapshots.clear)

    def test_snapshots_are_bounded_capped_and_expire(self):
        digest = snapshots.keep(URL1, "x" * (snapshots.MAX_BYTES + 50), now=0.0)
        self.assertEqual(len(digest), 64)
        self.assertEqual(len(snapshots.get(URL1, now=1.0)), snapshots.MAX_BYTES)
        self.assertEqual(snapshots.get(URL1, now=snapshots.TTL + 1), "")
        for index in range(snapshots.MAX_ITEMS + 5):
            snapshots.keep(f"https://x/{index}", "t", now=float(index))
        self.assertEqual(snapshots.get("https://x/0", now=100.0), "")
        self.assertEqual(snapshots.get(f"https://x/{snapshots.MAX_ITEMS + 4}", now=100.0), "t")


class CitationFlowTests(unittest.TestCase):
    def setUp(self):
        snapshots.clear()
        self.addCleanup(snapshots.clear)
        snapshots.keep(URL1, "La metropolitana C aprirà la stazione Colosseo il 16 dicembre.")
        snapshots.keep(URL2, "L'inflazione di ottobre è scesa all'1,2 per cento.")

    def test_sources_follow_the_research_order(self):
        self.assertEqual(citations.sources_of(steps()), [URL1, URL2])
        self.assertEqual(citations.sources_of([{"tool": "web_research", "result": "ERRORE: rete"}]), [])

    def test_a_false_quote_gets_one_rewrite_then_is_removed(self):
        work = steps()
        answer = "Il Comune dice «inventata di sana pianta» [1]. Apre a dicembre."
        with mock.patch.object(native_core, "symbol", lambda name: fake if name == "cite_check" else None):
            first, again = citations.settle(answer, work)
            self.assertTrue(again)
            self.assertEqual(work[-1]["tool"], citations.CHECK)
            self.assertIn("inventata di sana pianta", work[-1]["result"])
            final, again = citations.settle(answer, work)
        self.assertFalse(again)
        self.assertNotIn("inventata", final)
        self.assertNotIn("[1]", final)
        self.assertTrue(final.endswith(citations.removed_note()))

    def test_good_answers_and_answers_without_research_pass_untouched(self):
        with mock.patch.object(native_core, "symbol", lambda name: fake if name == "cite_check" else None):
            self.assertEqual(citations.settle("Apre a dicembre.", steps()), ("Apre a dicembre.", False))
            self.assertEqual(citations.settle("«inventata di sana pianta»", []), ("«inventata di sana pianta»", False))

    def test_without_the_native_module_nothing_is_blocked(self):
        with mock.patch.object(native_core, "symbol", lambda name: None):
            self.assertEqual(citations.review("«inventata di sana pianta»", steps()), [])

    @unittest.skipUnless(NATIVE, "nuxiva_native non disponibile")
    def test_native_check_confirms_real_quotes_and_rejects_invented_ones(self):
        good = citations.review("«aprirà la stazione Colosseo il 16 dicembre» [1]", steps())
        self.assertEqual(good, [])
        bad = citations.review("«la stazione aprirà a gennaio 2027 senza ritardi» [1] e [5]", steps())
        self.assertEqual({c["verdict"] for c in bad}, {"not_found", "bad_index"})

    def test_every_language_has_the_removal_note(self):
        for lang in ("it", "en", "fr", "es"):
            self.assertNotEqual(citations._messages(lang).get("citation_removed", ""), "")


if __name__ == "__main__":
    unittest.main()
