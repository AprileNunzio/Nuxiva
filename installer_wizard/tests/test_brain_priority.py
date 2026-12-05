import asyncio
import unittest
from unittest import mock

from agenti.brain import priority
from agenti.brain.priority import ASSIST, BACKGROUND, BULK, Scheduler


class SchedulerTest(unittest.TestCase):
    def setUp(self):
        self.patches = [mock.patch.object(priority, "POLL_SECONDS", 0.01),
                        mock.patch.dict(priority.GRACE, {BACKGROUND: 0.05, BULK: 0.2})]
        for p in self.patches:
            p.start()
        self.s = Scheduler()

    def tearDown(self):
        for p in self.patches:
            p.stop()

    def test_interactive_requests_never_wait(self):
        async def go():
            async with self.s.conversation():
                return await self.s.run(lambda: asyncio.sleep(0, "ok"))
        self.assertEqual(asyncio.run(go()), "ok")

    def test_levels_resume_in_order_after_the_conversation(self):
        async def go():
            async with self.s.conversation():
                self.assertFalse(self.s.free(ASSIST))
                self.assertFalse(self.s.free(BACKGROUND))
            self.assertTrue(self.s.free(ASSIST))
            self.assertFalse(self.s.free(BACKGROUND))
            await asyncio.sleep(0.08)
            self.assertTrue(self.s.free(BACKGROUND))
            self.assertFalse(self.s.free(BULK))
        asyncio.run(go())

    def test_background_request_waits_while_talking(self):
        order = []

        async def work():
            order.append("background")
            return "done"

        async def go():
            with self.s.background(BACKGROUND):
                async with self.s.conversation():
                    job = asyncio.ensure_future(self.s.run(work))
                    await asyncio.sleep(0.03)
                    order.append("talk")
                return await job
        self.assertEqual(asyncio.run(go()), "done")
        self.assertEqual(order, ["talk", "background"])

    def test_conversation_stops_a_running_background_request_and_repeats_it(self):
        calls = []

        async def work():
            calls.append(1)
            await asyncio.sleep(0.05 if len(calls) == 1 else 0)
            return len(calls)

        async def go():
            with self.s.background(BACKGROUND):
                job = asyncio.ensure_future(self.s.run(work))
            await asyncio.sleep(0.01)
            async with self.s.conversation():
                await asyncio.sleep(0.01)
            return await job
        self.assertEqual(asyncio.run(go()), 2)
        self.assertEqual(self.s.preempted, 1)

    def test_cancelling_the_caller_is_not_swallowed(self):
        async def go():
            with self.s.background(BACKGROUND):
                job = asyncio.ensure_future(self.s.run(lambda: asyncio.sleep(1)))
            await asyncio.sleep(0.01)
            job.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await job
        asyncio.run(go())


class RunnerPauseTest(unittest.TestCase):
    def test_projects_are_not_dispatched_while_talking(self):
        from agenti.agency import runner as runner_mod
        r = runner_mod.Runner()
        r.reconciled = True
        r.tuned_at = float("inf")
        call = mock.AsyncMock(return_value={"started": []})
        busy = Scheduler()
        busy.talking = 1
        with mock.patch.object(runner_mod.client, "call", call), mock.patch.object(runner_mod, "scheduler", busy):
            self.assertEqual(asyncio.run(r.tick()), 0)
        call.assert_not_called()


if __name__ == "__main__":
    unittest.main()
