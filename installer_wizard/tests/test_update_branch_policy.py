import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WIZARD = ROOT / "installer_wizard"
BACKEND = WIZARD / "backend"
for p in (str(ROOT), str(WIZARD), str(BACKEND)):
    if p not in sys.path:
        sys.path.insert(0, p)

from agenti.update_center.policy import (  # noqa: E402
    PolicyError,
    UpdatePolicy,
    load_policy,
    policy_to_env,
)


class TestUpdateBranchPolicy(unittest.TestCase):
    def test_defaults_to_main(self):
        env = {}
        policy = load_policy(lambda k, d="": env.get(k, d))
        self.assertEqual(policy.branch, "main")
        self.assertEqual(policy_to_env(policy)["NUXIVA_UPDATE_BRANCH"], "main")

    def test_accepts_beta_channel(self):
        env = {"NUXIVA_UPDATE_BRANCH": "beta"}
        policy = load_policy(lambda k, d="": env.get(k, d))
        self.assertEqual(policy.branch, "beta")
        self.assertEqual(policy_to_env(policy)["NUXIVA_UPDATE_BRANCH"], "beta")

    def test_invalid_env_falls_back_to_main_and_invalid_policy_raises(self):
        env = {"NUXIVA_UPDATE_BRANCH": "evil-branch"}
        policy = load_policy(lambda k, d="": env.get(k, d))
        self.assertEqual(policy.branch, "main")

        bad = UpdatePolicy(True, "03:00", 5, True, True, True, branch="unknown")
        with self.assertRaises(PolicyError):
            policy_to_env(bad)


if __name__ == "__main__":
    unittest.main()
