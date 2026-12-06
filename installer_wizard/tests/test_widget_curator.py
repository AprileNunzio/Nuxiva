import unittest

from agenti.desktop.curator import Curator, clean_dwell, clean_hours, within
from agenti.desktop.desk import Desk


class Clock:
    def __init__(self):
        self.now = 10_000.0
        self.hour = 9


def make(cap=2):
    clock = Clock()
    return clock, Curator(lambda: clock.now, lambda: clock.hour, cap)


def item(wid, priority=50, category="info", data=None, **extra):
    return {"id": wid, "key": wid, "priority": priority, "rank": priority, "category": category, "data": data or {"t": wid}, **extra}


def sig(data):
    return repr(sorted((data or {}).items()))


QUIET = {"sensing": False, "present": 0}


class CuratorTest(unittest.TestCase):
    def ids(self, curator, items, context=QUIET):
        return [i["id"] for i in curator.select(items, context, sig)]

    def test_fills_free_slots_by_score(self):
        _, c = make(2)
        self.assertEqual(sorted(self.ids(c, [item("a", 30), item("b", 60), item("c", 50)])), ["b", "c"])

    def test_rotates_after_dwell_instead_of_repeating(self):
        clock, c = make(2)
        items = [item(w, 50) for w in "abcd"]
        first = set(self.ids(c, items))
        clock.now += 400
        second = set(self.ids(c, items))
        self.assertTrue(second - first)
        self.assertEqual(len(second), 2)

    def test_everything_shown_when_it_fits(self):
        clock, c = make(4)
        items = [item(w) for w in "ab"]
        first = self.ids(c, items)
        clock.now += 1000
        self.assertEqual(sorted(self.ids(c, items)), sorted(first))

    def test_unseen_widgets_take_their_turn_before_repeats(self):
        clock, c = make(1)
        items = [item("a", 60), item("b", 55), item("c", 50)]
        order = [self.ids(c, items)[0]]
        for _ in range(2):
            clock.now += 200
            order.append(self.ids(c, items)[0])
        self.assertEqual(order, ["a", "b", "c"])

    def test_changed_content_skips_cooldown(self):
        clock, c = make(1)
        self.ids(c, [item("a", 60, data={"t": "1"}), item("b", 50)])
        clock.now += 200
        self.assertEqual(self.ids(c, [item("a", 60, data={"t": "1"}), item("b", 50)]), ["b"])
        clock.now += 1
        self.assertEqual(self.ids(c, [item("a", 60, data={"t": "2"}), item("b", 50)]), ["b"])
        clock.now += 200
        self.assertIn("a", self.ids(c, [item("a", 60, data={"t": "2"}), item("b", 50)]))

    def test_urgent_content_preempts_after_minimum_show(self):
        clock, c = make(1)
        self.ids(c, [item("a", 50)])
        clock.now += 20
        out = self.ids(c, [item("a", 50), item("x", 50, data={"level": "critical"})])
        self.assertEqual(out, ["x"])

    def test_no_preemption_before_minimum_show(self):
        clock, c = make(1)
        self.ids(c, [item("a", 50)])
        clock.now += 3
        self.assertEqual(self.ids(c, [item("a", 50), item("x", 50, data={"level": "critical"})]), ["a"])

    def test_hours_window_excludes_out_of_time_widgets(self):
        clock, c = make(2)
        night = item("n", 90, hours=[22, 6])
        self.assertEqual(self.ids(c, [night, item("a", 10)]), ["a"])
        clock.hour = 23
        self.assertIn("n", self.ids(c, [night, item("a", 10)]))

    def test_time_of_day_favours_matching_category(self):
        clock, c = make(1)
        morning = [item("news", 50, "info"), item("film", 50, "media")]
        self.assertEqual(self.ids(c, morning), ["news"])
        _, c2 = make(1)
        c2._hour = lambda: 23
        self.assertEqual(self.ids(c2, morning), ["film"])

    def test_nobody_home_favours_ambient_when_sensing(self):
        clock, c = make(1)
        clock.hour = 12
        alone = {"sensing": True, "present": 0}
        self.assertEqual(self.ids(c, [item("agenda", 55, "info"), item("clock", 50, "ambient")], alone), ["clock"])

    def test_people_present_favour_personal_widgets(self):
        clock, c = make(1)
        clock.hour = 12
        home = {"sensing": True, "present": 2}
        self.assertEqual(self.ids(c, [item("a", 52, "info"), item("p", 50, "personal")], home), ["p"])

    def test_duplicate_content_in_same_category_shown_once(self):
        _, c = make(4)
        out = self.ids(c, [item("a", 50, data={"t": "same"}), item("b", 40, data={"t": "same"})])
        self.assertEqual(out, ["a"])

    def test_vanished_widgets_free_their_slot(self):
        _, c = make(1)
        self.ids(c, [item("a", 60), item("b", 40)])
        self.assertEqual(self.ids(c, [item("b", 40)]), ["b"])

    def test_expired_flags_due_swap(self):
        clock, c = make(1)
        self.ids(c, [item("a"), item("b")])
        self.assertFalse(c.expired())
        clock.now += 1000
        self.assertTrue(c.expired())

    def test_manifest_cleaning(self):
        self.assertEqual(clean_dwell(5), 10)
        self.assertEqual(clean_dwell(9999), 600)
        self.assertIsNone(clean_dwell("x"))
        self.assertIsNone(clean_dwell(True))
        self.assertEqual(clean_hours([22, 6]), [22, 6])
        self.assertIsNone(clean_hours([25, 6]))
        self.assertIsNone(clean_hours("x"))
        self.assertTrue(within(23, 22, 6))
        self.assertFalse(within(12, 22, 6))


class DeskIntegrationTest(unittest.TestCase):
    def test_forced_always_first_and_optional_curated(self):
        desk = Desk.__new__(Desk)
        desk.widgets = {"alarm": {"category": "safety"}, "a": {"category": "info"}, "b": {"category": "info"}}
        desk.novelty = type("N", (), {"penalty": lambda s, w: 0.0, "exhausted": lambda s, w, g: False})()
        items = [{"id": "alarm", "key": "alarm", "priority": 95, "shown_at": 1.0, "data": {"x": "1"}, "urgent": True},
                 {"id": "a", "key": "a", "priority": 50, "shown_at": 1.0, "data": {"x": "a"}, "category": "info"},
                 {"id": "b", "key": "b", "priority": 40, "shown_at": 1.0, "data": {"x": "b"}, "category": "info"}]
        out = [i["id"] for i in desk._rotate(items)]
        self.assertEqual(out[0], "alarm")
        self.assertEqual(sorted(out[1:]), ["a", "b"])


if __name__ == "__main__":
    unittest.main()
