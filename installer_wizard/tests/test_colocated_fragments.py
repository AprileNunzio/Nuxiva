import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
for extra in (ROOT, ROOT / "backend"):
    if str(extra) not in sys.path:
        sys.path.insert(0, str(extra))

from config import WEB_DIR
from agenti.locale.colocated.domain import Locale, Scope
from agenti.locale.colocated.errors import BundleCorrupted
from agenti.locale.colocated.repository import LanguageFileRepository
from agenti.locale.colocated.resolver import BundleResolver
from agenti.locale.colocated.roots import ScopeRoots


def write(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload), encoding="utf-8")


class FragmentTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.base = Path(self.tmp.name) / "language" / "it.json"
        write(self.base, {"meta": {"locale": "it"}, "dictionary": {"title": "Titolo"}})

    def tearDown(self):
        self.tmp.cleanup()

    def test_fragments_join_the_base_dictionary(self):
        write(self.base.with_suffix("") / "weather.json", {"dictionary": {"wx_rain": "Pioggia"}})
        self.assertEqual(dict(LanguageFileRepository().dictionary(self.base)), {"title": "Titolo", "wx_rain": "Pioggia"})

    def test_duplicate_key_is_rejected(self):
        write(self.base.with_suffix("") / "a.json", {"dictionary": {"title": "Altro"}})
        with self.assertRaises(BundleCorrupted):
            LanguageFileRepository().dictionary(self.base)

    def test_fragment_with_extra_sections_is_rejected(self):
        write(self.base.with_suffix("") / "a.json", {"meta": {}, "dictionary": {"x": "y"}})
        with self.assertRaises(BundleCorrupted):
            LanguageFileRepository().dictionary(self.base)

    def test_changed_fragment_invalidates_the_cache(self):
        repository = LanguageFileRepository()
        part = self.base.with_suffix("") / "a.json"
        write(part, {"dictionary": {"one": "Uno"}})
        self.assertIn("one", repository.dictionary(self.base))
        write(part, {"dictionary": {"one": "Uno", "two": "Due"}})
        self.assertIn("two", repository.dictionary(self.base))

    def test_symlinked_fragment_is_ignored(self):
        outside = Path(self.tmp.name) / "outside.json"
        write(outside, {"dictionary": {"leak": "x"}})
        folder = self.base.with_suffix("")
        folder.mkdir()
        (folder / "leak.json").symlink_to(outside)
        self.assertNotIn("leak", LanguageFileRepository().dictionary(self.base))


class DisplayBundleTests(unittest.TestCase):
    def test_display_bundle_still_holds_every_split_key(self):
        resolver = BundleResolver(ScopeRoots({"web": (WEB_DIR,)}), LanguageFileRepository(), ("en", "it"))
        for code in ("it", "en", "es", "fr"):
            bundle = resolver.resolve(Scope.parse("web/display"), Locale.parse(code, frozenset({"it", "en", "es", "fr"})))
            keys = set(bundle.dictionary)
            self.assertTrue(any(k.startswith("wx_") for k in keys), code)
            self.assertTrue(any(k.startswith("agency_") for k in keys), code)
            self.assertEqual(bundle.fallback_keys, (), code)


if __name__ == "__main__":
    unittest.main()
