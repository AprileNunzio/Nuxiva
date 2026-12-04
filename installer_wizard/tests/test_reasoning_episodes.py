import json
import time
import unittest
from unittest import mock

import native_core
from agenti.reasoning import episodes

NATIVE = native_core.symbol("RustEpisodeBook") is not None


class Fake:
    def __init__(self):
        self.calls = []

    def record(self, capability, status, follow_up, verified, shape, day):
        self.calls.append((capability, status, follow_up, verified, shape))
        return '"ok"'

    def snapshot(self):
        return "{}"


class EpisodeShapeTest(unittest.TestCase):
    def test_shape_ignores_values_but_not_roles(self):
        first = {"intent": "send_mail", "entities": [{"role": "recipient", "value": "a"}, {"role": "body", "value": "x"}]}
        second = {"intent": "send_mail", "entities": [{"role": "body", "value": "y"}, {"role": "recipient", "value": "b"}]}
        third = {"intent": "send_mail", "entities": [{"role": "recipient", "value": "a"}]}
        self.assertEqual(episodes.shape_of(first), episodes.shape_of(second))
        self.assertNotEqual(episodes.shape_of(first), episodes.shape_of(third))

    def test_steps_follow_the_plan_capabilities(self):
        plan = {"steps": [{"id": "s1", "capability": "mail.send"}, {"id": "s2"}]}
        report = {"steps": [{"step": "s1", "status": "done", "evidence": "verified"}, {"step": "s2", "status": "done"}]}
        self.assertEqual(episodes.steps_of(report, plan), [{"capability": "mail.send", "status": "done", "verified": True}])


class EpisodeFollowUpTest(unittest.TestCase):
    def setUp(self):
        self.fake = Fake()
        self.patches = [mock.patch.object(episodes, "book", return_value=self.fake), mock.patch.object(episodes.state, "_write")]
        for p in self.patches:
            p.start()
        episodes._pending = None

    def tearDown(self):
        for p in self.patches:
            p.stop()
        episodes._pending = None

    def _begin(self, shape="s1"):
        plan = {"steps": [{"id": "s1", "capability": "mail.send"}]}
        report = {"steps": [{"step": "s1", "status": "failed", "evidence": "unverified"}]}
        episodes.begin(report, plan, shape)

    def test_same_shape_soon_after_is_redone(self):
        self._begin()
        episodes.resolve("s1")
        self.assertEqual(self.fake.calls[0][2], "redone")

    def test_different_shape_is_accepted(self):
        self._begin()
        episodes.resolve("other")
        self.assertEqual(self.fake.calls[0][2], "accepted")

    def test_no_next_message_is_silent(self):
        self._begin()
        episodes.resolve(None)
        self.assertEqual(self.fake.calls[0][2], "silent")

    def test_stale_episode_is_silent(self):
        self._begin()
        episodes._pending["at"] = time.time() - episodes.WINDOW_S - 5
        episodes.resolve("s1")
        self.assertEqual(self.fake.calls[0][2], "silent")

    def test_nothing_pending_records_nothing(self):
        episodes.resolve("s1")
        self.assertEqual(self.fake.calls, [])


@unittest.skipUnless(NATIVE, "modulo nativo assente")
class EpisodeNativeTest(unittest.TestCase):
    def test_three_distinct_mistakes_make_learning_ready(self):
        book = native_core.symbol("RustEpisodeBook")()
        for shape in ("s1", "s2", "s3"):
            self.assertEqual(json.loads(book.record("mail.send", "failed", "redone", True, shape, 5)), "mistake")
        ready = json.loads(book.ready(5))
        self.assertEqual(len(ready), 1)
        self.assertEqual(ready[0]["key"]["id"], "mail.send")
        book.mark_run("mail.send", 5)
        self.assertEqual(json.loads(book.ready(5)), [])

    def test_unverified_success_does_not_teach(self):
        book = native_core.symbol("RustEpisodeBook")()
        self.assertEqual(json.loads(book.record("mail.send", "done", "accepted", False, "s1", 5)), "unsure")
        with self.assertRaises(ValueError):
            book.record("Bad Cap", "done", "accepted", True, "s1", 5)
