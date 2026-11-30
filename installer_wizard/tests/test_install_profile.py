import unittest
from unittest import mock

from backend import feature_registry, install_profile


def manifest(fid, toggle=True, env=None):
    base = {"id": fid, "name": fid, "essential": fid == "telegram"}
    if toggle:
        base["toggle"] = {"env": env or f"NUXIVA_{fid.upper()}"}
    return base


class ProfileTest(unittest.TestCase):
    def test_default_profile_is_full_and_keeps_everything(self):
        with mock.patch.dict("os.environ", {"NUXIVA_PROFILE": ""}):
            self.assertEqual(install_profile.current(), "full")
            self.assertFalse(install_profile.starts_off("home_assistant", manifest("home_assistant")))

    def test_unknown_profile_falls_back_to_full(self):
        with mock.patch.dict("os.environ", {"NUXIVA_PROFILE": "boh"}):
            self.assertEqual(install_profile.current(), "full")

    def test_light_profile_turns_optional_features_off(self):
        with mock.patch.dict("os.environ", {"NUXIVA_PROFILE": "light"}):
            self.assertTrue(install_profile.starts_off("home_assistant", manifest("home_assistant")))
            self.assertFalse(install_profile.starts_off("telegram", manifest("telegram")))
            self.assertFalse(install_profile.starts_off("chat", manifest("chat", toggle=False)))


class RegistryInitialModeTest(unittest.TestCase):
    def setUp(self):
        self.registry = feature_registry.Registry.__new__(feature_registry.Registry)
        self.registry.hooks = {}

    def mode(self, fid, profile, env=None):
        with mock.patch.dict("os.environ", {"NUXIVA_PROFILE": profile}), \
                mock.patch.object(feature_registry, "read_env", return_value=env or {}):
            return self.registry._initial_mode(manifest(fid))

    def test_light_profile_starts_optional_features_disabled(self):
        self.assertEqual(self.mode("home_assistant", "light"), "0")
        self.assertEqual(self.mode("telegram", "light"), "auto")

    def test_full_profile_is_unchanged(self):
        self.assertEqual(self.mode("home_assistant", "full"), "auto")

    def test_an_explicit_setting_beats_the_profile(self):
        self.assertEqual(self.mode("home_assistant", "light", {"NUXIVA_HOME_ASSISTANT": "1"}), "auto")


if __name__ == "__main__":
    unittest.main()
