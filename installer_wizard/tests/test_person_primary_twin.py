import tempfile
import unittest
from pathlib import Path

from agenti.people.photos import delete_photo, primary_twin


class TestPersonPrimaryTwin(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.folder = Path(self.tmp.name)
        (self.folder / "photos").mkdir()
        (self.folder / "photos" / "photo_1.jpg").write_bytes(b"uno")
        (self.folder / "photos" / "photo_2.jpg").write_bytes(b"due")
        (self.folder / "photo.jpg").write_bytes(b"due")

    def test_primary_is_shown_once_as_its_twin(self):
        self.assertEqual(primary_twin(self.folder), "photo_2.jpg")

    def test_deleting_the_primary_never_brings_it_back(self):
        delete_photo(self.folder, "photo_primary", lambda stem: "front")
        self.assertFalse((self.folder / "photos" / "photo_2.jpg").exists())
        self.assertEqual((self.folder / "photo.jpg").read_bytes(), b"uno")
        self.assertEqual(primary_twin(self.folder), "photo_1.jpg")
        delete_photo(self.folder, "photo_1.jpg", lambda stem: "front")
        self.assertFalse((self.folder / "photo.jpg").exists())
        self.assertEqual(primary_twin(self.folder), "")


if __name__ == "__main__":
    unittest.main()
