import json
import unittest

from agenti.tasks import queue as taskq


def fresh():
    taskq._incident["desk"] = None
    taskq._incident["last"] = {}
    taskq._handlers.clear()


def run(kind):
    return json.loads(taskq.dispatch(taskq.spec(f"t-{kind}", kind)))


class TaskIncidentTest(unittest.TestCase):
    def setUp(self):
        fresh()
        self.addCleanup(fresh)

    def test_repeated_failures_group_into_one_incident(self):
        calls = {"n": 0}

        def failing(_ref, _scope):
            calls["n"] += 1
            raise ValueError(f"disk 0x{calls['n']:04x} unreadable at /tmp/job{calls['n']}")

        taskq.register("sync.docs", failing)
        for _ in range(3):
            self.assertEqual(run("sync.docs")["error"]["code"], "task.failed")
        groups = taskq.open_incidents()
        self.assertEqual(len(groups), 1)
        self.assertEqual(groups[0]["count"], 3)

    def test_success_after_failure_closes_the_incident(self):
        state = {"ok": False}

        def flaky(_ref, _scope):
            if not state["ok"]:
                raise RuntimeError("upstream down")
            return ["done"]

        taskq.register("sync.mail", flaky)
        run("sync.mail")
        self.assertEqual(len(taskq.open_incidents()), 1)
        state["ok"] = True
        self.assertEqual(run("sync.mail")["evidence"], ["done"])
        self.assertEqual(taskq.open_incidents(), [])

    def test_transient_failure_is_reported_as_transient(self):
        def slow(_ref, _scope):
            raise taskq.TransientError("task.busy")

        taskq.register("sync.cal", slow)
        out = run("sync.cal")
        self.assertTrue(out["error"]["transient"])
        self.assertEqual(len(taskq.open_incidents()), 1)


if __name__ == "__main__":
    unittest.main()
