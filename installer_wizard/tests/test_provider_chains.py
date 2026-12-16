import unittest

from tests.anatomy_support import SLOT, WorkspaceCase

import anatomy_dispatcher
import nxpkg

OK = "def run(p):\n    return {'gesture': 'ok_%s'}\n"
BROKEN = "def run(p):\n    raise RuntimeError('boom')\n"


class ProviderChainTests(WorkspaceCase):
    def install(self, algo_id, code):
        directory = self.make_algo(algo_id, code=code)
        nxpkg.install_nxpkg(self.pack(directory, algo_id), user_dir=self.user_dir)

    def slot(self):
        return next(s for s in self.scanner.scan()["slots"] if s["slot"] == SLOT)

    def test_default_chain_is_active_then_default(self):
        slot = self.slot()
        self.assertEqual(slot["fallback_chain"], [])
        self.assertEqual(slot["effective_chain"], [slot["default_algorithm"]])

    def test_chain_is_validated_and_persisted(self):
        self.install("algo_chain_a", OK % "a")
        self.install("algo_chain_b", OK % "b")
        slot = self.scanner.set_chain(SLOT, ["algo_chain_a", "algo_chain_b"])
        entry = next(s for s in slot["slots"] if s["slot"] == SLOT)
        self.assertEqual(entry["fallback_chain"], ["algo_chain_a", "algo_chain_b"])
        self.assertEqual(entry["effective_chain"], [entry["default_algorithm"], "algo_chain_a", "algo_chain_b"])
        with self.assertRaises(ValueError):
            self.scanner.set_chain(SLOT, ["missing"])
        with self.assertRaises(ValueError):
            self.scanner.set_chain(SLOT, ["algo_chain_a", "algo_chain_a"])
        with self.assertRaises(KeyError):
            self.scanner.set_chain("senses.nothing.here", [])
        self.scanner.set_chain(SLOT, [])
        self.assertEqual(self.slot()["fallback_chain"], [])

    def test_dispatcher_walks_the_whole_chain_in_order(self):
        self.install("algo_chain_bad1", BROKEN)
        self.install("algo_chain_bad2", BROKEN)
        self.install("algo_chain_good", OK % "good")
        self.scanner.select_algorithm(SLOT, "algo_chain_bad1")
        self.scanner.set_chain(SLOT, ["algo_chain_bad2", "algo_chain_good"])
        out = self.dispatcher.dispatch(SLOT, {"landmarks": [[0, 0]] * 5}, timeout_ms=2000)
        self.assertEqual(out["algorithm_id"], "algo_chain_good")
        self.assertTrue(out["fallback_used"])
        self.assertEqual(out["requested_algorithm_id"], "algo_chain_bad1")
        self.assertEqual([a["algorithm_id"] for a in out["attempts"]], ["algo_chain_bad1", "algo_chain_bad2", "algo_chain_good"])
        self.assertIn("RuntimeError", out["fallback_reason"])

    def test_system_default_is_last_resort(self):
        self.install("algo_chain_bad1", BROKEN)
        self.scanner.select_algorithm(SLOT, "algo_chain_bad1")
        out = self.dispatcher.dispatch(SLOT, {"landmarks": [[0, 0]] * 5}, timeout_ms=2000)
        self.assertTrue(out["fallback_used"])
        self.assertEqual(out["algorithm_id"], self.slot()["default_algorithm"])

    def test_circuit_breaker_skips_a_failing_provider_then_recovers(self):
        self.install("algo_chain_bad1", BROKEN)
        self.scanner.select_algorithm(SLOT, "algo_chain_bad1")
        for _ in range(anatomy_dispatcher.BREAKER_THRESHOLD):
            self.dispatcher.dispatch(SLOT, {"landmarks": [[0, 0]] * 5}, timeout_ms=2000)
        out = self.dispatcher.dispatch(SLOT, {"landmarks": [[0, 0]] * 5}, timeout_ms=2000)
        self.assertEqual([a["algorithm_id"] for a in out["attempts"]], [self.slot()["default_algorithm"]])
        self.dispatcher._breaker[f"{SLOT}:algo_chain_bad1"] = (anatomy_dispatcher.BREAKER_THRESHOLD, 0.0)
        out = self.dispatcher.dispatch(SLOT, {"landmarks": [[0, 0]] * 5}, timeout_ms=2000)
        self.assertEqual(out["attempts"][0]["algorithm_id"], "algo_chain_bad1")

    def test_all_providers_failing_raises(self):
        self.install("algo_chain_bad1", BROKEN)
        self.scanner.select_algorithm(SLOT, "algo_chain_bad1")
        original = self.dispatcher._execute_one

        def always_fail(algo, payload, timeout_ms):
            raise anatomy_dispatcher.DispatchError("down")

        self.dispatcher._execute_one = always_fail
        with self.assertRaises(anatomy_dispatcher.DispatchError):
            self.dispatcher.dispatch(SLOT, {})
        self.dispatcher._execute_one = original


if __name__ == "__main__":
    unittest.main()
