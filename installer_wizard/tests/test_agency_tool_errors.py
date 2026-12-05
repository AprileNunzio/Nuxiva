import asyncio
import unittest
from unittest import mock

from agenti.agency import runner as runner_module
from agenti.agency import tools


class MalformedToolCallTest(unittest.TestCase):
    def test_missing_field_becomes_an_observation_for_the_agent(self):
        ctx = tools.Context("shop", "shop", task="IVA")
        with mock.patch.object(tools.feature, "forge_enabled", return_value=True), \
                mock.patch.object(tools.smith, "forge", side_effect=KeyError("purpose")):
            result = asyncio.run(tools.call(ctx, "forge_tool", {"name": "x"}))
        self.assertTrue(result.startswith("error: malformed call to forge_tool"))
        self.assertIn("purpose", result)


class RunnerCrashTest(unittest.TestCase):
    def test_internal_error_sends_the_task_back_for_rework(self):
        calls = []

        async def fake_call(op, **fields):
            calls.append((op, fields))
            return {}

        async def broken(*_args):
            raise KeyError("goal")

        run = runner_module.Runner()
        with mock.patch.object(runner_module.client, "call", side_effect=fake_call), \
                mock.patch.object(run, "_work", side_effect=broken):
            asyncio.run(run.work("shop", "design"))
        self.assertEqual(calls[0][0], "task_update")
        self.assertEqual(calls[0][1]["action"], "rework")
        self.assertIn("KeyError", calls[0][1]["feedback"])


if __name__ == "__main__":
    unittest.main()
