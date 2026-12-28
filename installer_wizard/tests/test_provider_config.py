import os
import unittest

from tests.anatomy_support import SLOT, WorkspaceCase

import nxpkg
from provider_config import ProviderConfigError, ProviderSecrets, clean_config, resolved_params, validate_params

CONFIG = """
[config]
secrets = ["api_key"]

[config.params.threshold]
type = "float"
min = 0.0
max = 1.0
default = 0.5

[config.params.mode]
type = "str"
choices = ["fast", "exact"]
default = "fast"
"""

CODE = "def run(p):\n    cfg = p.get('_provider', {})\n    return {'gesture': 'cfg', 'params': cfg.get('params'), 'secrets': cfg.get('secrets')}\n"


class ConfigSchemaTests(WorkspaceCase):
    def test_clean_config_drops_invalid_entries(self):
        cfg = clean_config({"params": {"ok_one": {"type": "int", "min": 1, "max": 5, "default": 3}, "Bad Name": {"type": "int"}, "weird": {"type": "object"}}, "secrets": ["api_key", "Bad Key", "api_key"]})
        self.assertEqual(list(cfg["params"]), ["ok_one"])
        self.assertEqual(cfg["secrets"], ["api_key"])
        self.assertEqual(clean_config("nope"), {"params": {}, "secrets": []})

    def test_param_validation_bounds_and_types(self):
        cfg = clean_config({"params": {"level": {"type": "int", "min": 1, "max": 5, "default": 3}, "mode": {"type": "str", "choices": ["a", "b"], "default": "a"}, "on": {"type": "bool"}}})
        self.assertEqual(validate_params(cfg, {"level": 4, "mode": "b", "on": True}), {"level": 4, "mode": "b", "on": True})
        for bad in ({"level": 9}, {"level": 1.5}, {"level": True}, {"level": "3"}, {"mode": "c"}, {"on": 1}, {"unknown": 1}, {"level": float("nan")}):
            with self.assertRaises(ProviderConfigError, msg=str(bad)):
                validate_params(cfg, bad)
        with self.assertRaises(ProviderConfigError):
            validate_params(cfg, ["level"])
        self.assertEqual(resolved_params(cfg, {"level": 99, "mode": "b"}), {"level": 3, "mode": "b", "on": False})


class VaultCase(WorkspaceCase):
    def setUp(self):
        super().setUp()
        self._old = os.environ.get("NUXIVA_PROVIDER_VAULT_DIR")
        os.environ["NUXIVA_PROVIDER_VAULT_DIR"] = str(self.base / "vault")
        self.vault = ProviderSecrets()

    def tearDown(self):
        if self._old is None:
            os.environ.pop("NUXIVA_PROVIDER_VAULT_DIR", None)
        else:
            os.environ["NUXIVA_PROVIDER_VAULT_DIR"] = self._old
        super().tearDown()


class SecretVaultTests(VaultCase):
    def test_secrets_are_encrypted_scoped_and_validated(self):
        self.vault.set(SLOT, "algo_x", ["api_key"], "api_key", "sk-very-secret-value")
        raw = (self.base / "vault" / "provider.vault").read_bytes()
        self.assertNotIn(b"sk-very-secret-value", raw)
        self.assertEqual(self.vault.get(SLOT, "algo_x", ["api_key"]), {"api_key": "sk-very-secret-value"})
        self.assertEqual(self.vault.get(SLOT, "algo_y", ["api_key"]), {})
        self.assertEqual(self.vault.get(SLOT, "algo_x", []), {})
        self.assertEqual(self.vault.names_set(SLOT, "algo_x"), ["api_key"])
        with self.assertRaises(ProviderConfigError):
            self.vault.set(SLOT, "algo_x", ["api_key"], "other", "sk-very-secret-value")
        with self.assertRaises(ProviderConfigError):
            self.vault.set(SLOT, "algo_x", ["api_key"], "api_key", "short")
        self.assertTrue(self.vault.delete(SLOT, "algo_x", "api_key"))
        self.assertFalse(self.vault.delete(SLOT, "algo_x", "api_key"))
        mode = (self.base / "vault" / "provider.vault").stat().st_mode & 0o777
        self.assertEqual(mode, 0o600)


class ProviderRuntimeTests(VaultCase):
    def install(self):
        directory = self.make_algo("algo_cfg", code=CODE, manifest_edit=lambda t: t + "\n" + CONFIG)
        nxpkg.install_nxpkg(self.pack(directory, "algo_cfg"), user_dir=self.user_dir)
        self.scanner.select_algorithm(SLOT, "algo_cfg")

    def test_params_and_secrets_reach_only_their_provider(self):
        self.install()
        entry = next(s for s in self.scanner.scan()["slots"] if s["slot"] == SLOT)
        self.assertEqual(entry["params"]["algo_cfg"], {"threshold": 0.5, "mode": "fast"})

        self.scanner.set_params(SLOT, "algo_cfg", {"threshold": 0.8})
        self.vault.set(SLOT, "algo_cfg", ["api_key"], "api_key", "sk-very-secret-value")
        out = self.dispatcher.dispatch(SLOT, {"landmarks": [[0, 0]] * 5}, timeout_ms=3000)
        self.assertEqual(out["algorithm_id"], "algo_cfg")
        self.assertEqual(out["result"]["params"], {"threshold": 0.8, "mode": "fast"})
        self.assertEqual(out["result"]["secrets"], {"api_key": "sk-very-secret-value"})

        for bad in ({"threshold": 5}, {"mode": "slow"}, {"nope": 1}):
            with self.assertRaises(ValueError):
                self.scanner.set_params(SLOT, "algo_cfg", bad)
        with self.assertRaises(ValueError):
            self.scanner.set_params(SLOT, "missing", {})
        snapshot_text = str(self.scanner.scan())
        self.assertNotIn("sk-very-secret-value", snapshot_text)


if __name__ == "__main__":
    unittest.main()
