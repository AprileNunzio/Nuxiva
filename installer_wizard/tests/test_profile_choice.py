import unittest
from unittest import mock

from agenti.hardware.profile import choice
from backend import feature_registry

ESSENTIAL = {"ear", "telegram"}


def registry_with(modes):
    reg = feature_registry.Registry.__new__(feature_registry.Registry)
    reg.hooks = {}
    reg.features = {fid: {"id": fid, "name": fid, "toggle": {"env": f"NUXIVA_{fid.upper()}"}, "essential": fid in ESSENTIAL}
                    for fid in modes}
    reg.features["chat"] = {"id": "chat", "name": "chat"}
    reg.state = {"features": {fid: {"mode": mode} for fid, mode in modes.items()}}
    reg._save_state = lambda: None
    reg._rec = lambda fid: reg.state["features"].setdefault(fid, {})
    return reg


class ApplyProfileTest(unittest.TestCase):
    def test_light_turns_off_only_optional_features_and_remembers_why(self):
        reg = registry_with({"ear": "auto", "home_assistant": "auto", "music": "0"})
        with mock.patch.object(feature_registry.store, "touch"):
            result = reg.apply_profile("light")
        self.assertEqual(result["off"], ["home_assistant"])
        self.assertEqual(reg._rec("home_assistant"), {"mode": "0", "by_profile": True})
        self.assertEqual(reg._rec("ear")["mode"], "auto")
        self.assertEqual(reg._rec("music"), {"mode": "0"})

    def test_full_restores_only_what_the_profile_had_turned_off(self):
        reg = registry_with({"ear": "auto", "home_assistant": "auto", "music": "0"})
        with mock.patch.object(feature_registry.store, "touch"):
            reg.apply_profile("light")
            result = reg.apply_profile("full")
        self.assertEqual(result["restored"], ["home_assistant"])
        self.assertEqual(reg._rec("home_assistant"), {"mode": "auto"})
        self.assertEqual(reg._rec("music"), {"mode": "0"})

    def test_a_manual_change_removes_the_profile_mark(self):
        reg = registry_with({"home_assistant": "auto"})
        with mock.patch.object(feature_registry.store, "touch"):
            reg.apply_profile("light")
            reg.set_mode("home_assistant", "1")
            result = reg.apply_profile("full")
        self.assertEqual(result["restored"], [])
        self.assertEqual(reg._rec("home_assistant")["mode"], "1")

    def test_unknown_profile_is_rejected(self):
        with self.assertRaises(ValueError):
            registry_with({"ear": "auto"}).apply_profile("boh")


class ChoiceTest(unittest.TestCase):
    def test_apply_saves_the_profile_and_the_chosen_flag(self):
        reg = registry_with({"ear": "auto", "home_assistant": "auto"})
        reg.scan = lambda: None
        written = {}
        with mock.patch.object(choice, "registry", reg), mock.patch.object(choice, "write_env", written.update), \
                mock.patch.object(choice, "background", lambda coro: coro.close() if hasattr(coro, "close") else None), \
                mock.patch.object(reg, "sync", mock.AsyncMock()), mock.patch.object(feature_registry.store, "touch"):
            result = choice.apply("light")
        self.assertEqual(written, {"NUXIVA_PROFILE": "light", "NUXIVA_PROFILE_CHOSEN": "1"})
        self.assertEqual(result["profile"], "light")
        self.assertEqual(result["off"], ["home_assistant"])

    def test_chosen_follows_the_flag(self):
        with mock.patch.dict("os.environ", {"NUXIVA_PROFILE_CHOSEN": "1"}):
            self.assertTrue(choice.chosen())
        with mock.patch.dict("os.environ", {"NUXIVA_PROFILE_CHOSEN": ""}):
            with mock.patch.object(choice, "env_get", return_value=""):
                self.assertFalse(choice.chosen())

    def test_rows_list_optional_features_with_the_light_flag(self):
        reg = registry_with({"ear": "auto", "home_assistant": "auto"})
        reg.scan = lambda: None
        with mock.patch.object(choice, "registry", reg):
            rows = choice.feature_rows()
        self.assertEqual([r["id"] for r in rows], ["ear", "home_assistant"])
        self.assertEqual([r["light"] for r in rows], [True, False])


if __name__ == "__main__":
    unittest.main()
