import unittest

from agenti.avatars import movements


class MovementLibraryTest(unittest.TestCase):
    def test_profiles_grow_with_the_device(self):
        light, standard, full = (len(movements.actions(p)) for p in movements.PROFILES)
        self.assertLess(light, standard)
        self.assertLess(standard, full)

    def test_profile_setting_wins_over_detection(self):
        self.assertEqual(movements.profile("light"), "light")
        self.assertIn(movements.profile("auto"), movements.PROFILES)

    def test_validate_rejects_invented_actions_and_characters(self):
        self.assertIsNone(movements.validate({"personaggio": "eve", "azione": "inventata"}, "full"))
        self.assertIsNone(movements.validate({"personaggio": "x", "azione": "salutare"}, "full"))
        ok = movements.validate({"personaggio": "eve", "azione": "salutare", "velocita": 99, "tags": ["zzz"]}, "full")
        self.assertEqual(ok, {"personaggio": "eve", "azione": "salutare", "tags": []})

    def test_resolve_blocks_traversal_and_heavy_categories(self):
        for bad in ("../x.fbx", "animazioni_60fps/../../x.fbx", "altro/x.fbx", "animazioni_60fps/danza/x.fbx"):
            with self.assertRaises(ValueError):
                movements.resolve(bad, "light")
        self.assertTrue(movements.resolve("personaggi/eve/eve.fbx", "light").is_file())

    def test_characters_come_from_folders_and_share_clips(self):
        self.assertEqual(set(movements.characters()), {"eve", "leonard"})


class WidgetLifetimeTest(unittest.TestCase):
    def test_default_lifetimes(self):
        from agenti.desktop.lifetime import BUILT_IN, GENERATED, lifetime
        self.assertEqual(lifetime(30, {}, {}), 30)
        self.assertEqual(lifetime(0, {}, {}), 0)
        self.assertEqual(lifetime(None, {"ttl": 60}, {}), 60)
        self.assertIsNone(lifetime(None, {}, {"sticky": True}))
        self.assertIsNone(lifetime(None, {}, {"refresh": 30}))
        self.assertEqual(lifetime(None, {}, {"source": "ai"}), GENERATED)
        self.assertEqual(lifetime(None, {}, {"source": "system"}), BUILT_IN)


class ShippedCharacterTest(unittest.TestCase):
    def test_library_characters_are_listed_and_selectable(self):
        import tempfile
        from pathlib import Path
        from unittest import mock

        from agenti.avatars import movements, store

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with mock.patch.object(store, "ROOT", root), mock.patch.object(store, "ACTIVE_FILE", root / "active.txt"):
                names = {item["name"] for item in store.listing()["avatars"]}
                self.assertEqual(names, set(movements.characters()))
                for name in names:
                    store.set_active(name)
                    self.assertEqual(store.active(), name)
                    self.assertTrue(store.active_model_url().startswith(f"/api/avatars/movements/files/personaggi/{name}/"))
