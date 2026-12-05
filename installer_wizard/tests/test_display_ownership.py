import json
import unittest
from unittest import mock

from starlette.requests import Request

import auth
import snapshot
from agenti.chat import turns
from agenti.desktop import ownership
from agenti.desktop.desk import desk


def request(cookies: dict[str, str], host: str = "192.168.1.20", scheme: str = "http") -> Request:
    header = "; ".join(f"{k}={v}" for k, v in cookies.items()).encode()
    return Request({"type": "http", "method": "GET", "scheme": scheme, "path": "/api/state", "query_string": b"",
                    "headers": [(b"host", b"192.168.1.197"), (b"cookie", header)] if cookies else [(b"host", b"192.168.1.197")],
                    "client": (host, 50000), "server": ("192.168.1.197", 80)})


SNAP = {
    "desk": [{"key": "clock", "owner": None}, {"key": "mine", "owner": "user:nunzio"}, {"key": "theirs", "owner": "display:abc"}],
    "live_dialogue": {"user_text": "segreto", "owner": "display:abc"},
    "version": 7,
}


class LensTests(unittest.TestCase):

    def test_viewer_sees_household_items_and_only_their_own(self):
        seen = ownership.lens(SNAP, "user:nunzio")
        self.assertEqual([i["key"] for i in seen["desk"]], ["clock", "mine"])
        self.assertIsNone(seen["live_dialogue"])
        self.assertEqual(seen["version"], 7)

    def test_owner_of_the_dialogue_keeps_it(self):
        seen = ownership.lens(SNAP, "display:abc")
        self.assertEqual(seen["live_dialogue"]["user_text"], "segreto")
        self.assertEqual([i["key"] for i in seen["desk"]], ["clock", "theirs"])

    def test_anonymous_viewer_gets_only_unowned_items(self):
        seen = ownership.lens(SNAP, None)
        self.assertEqual([i["key"] for i in seen["desk"]], ["clock"])

    def test_untouched_snapshot_is_shared_as_is(self):
        plain = {"desk": [{"key": "clock"}], "live_dialogue": None}
        self.assertIs(ownership.lens(plain, "user:x"), plain)

    def test_filtered_builds_get_their_own_stable_numbers(self):
        first = ownership.build_number(10, "user:a")
        self.assertEqual(ownership.build_number(10, "user:a"), first)
        self.assertNotEqual(ownership.build_number(10, "user:b"), first)
        self.assertNotEqual(ownership.build_number(11, "user:a"), first)
        self.assertGreater(first, 10 ** 9)


class OwnerTests(unittest.TestCase):

    def test_display_cookie_gives_a_stable_owner_per_browser(self):
        token = auth.issue("display")
        one = turns.request_owner(request({auth.DISPLAY_COOKIE: token}))
        self.assertEqual(one[0], "display")
        self.assertEqual(turns.request_owner(request({auth.DISPLAY_COOKIE: token})), one)
        self.assertNotEqual(turns.request_owner(request({auth.DISPLAY_COOKIE: token}, host="192.168.1.21")), one)

    def test_forged_cookie_has_no_owner(self):
        self.assertIsNone(turns.request_owner(request({auth.DISPLAY_COOKIE: "falso"})))
        self.assertIsNone(turns.request_owner(request({})))

    def test_widgets_opened_during_a_turn_belong_to_its_owner(self):
        wid = "test_owned_widget"
        fake = {"id": wid, "replaces": [], "size": "s"}
        patch = mock.patch.dict(desk.widgets, {wid: fake})
        patch.start()
        self.addCleanup(patch.stop)
        quiet = mock.patch.object(desk, "publish")
        quiet.start()
        self.addCleanup(quiet.stop)
        token = turns.owner.set(("user", "nunzio"))
        try:
            desk.show(wid, {"x": 1}, key="test:owned")
        finally:
            turns.owner.reset(token)
        desk.show(wid, {"x": 2}, key="test:household")
        try:
            self.assertEqual(desk.instances["test:owned"]["owner"], "user:nunzio")
            self.assertIsNone(desk.instances["test:household"]["owner"])
        finally:
            desk.hide(key="test:owned")
            desk.hide(key="test:household")


class ViewerSnapshotTests(unittest.TestCase):

    def setUp(self):
        snapshot._shared.clear()

    def test_each_viewer_receives_a_filtered_build(self):
        token = auth.issue("display")
        viewer = request({auth.DISPLAY_COOKIE: token})
        mine = ownership.of_request(viewer)
        snap = {"desk": [{"key": "a", "owner": mine}, {"key": "b", "owner": "user:altro"}], "live_dialogue": {"owner": "user:altro"}}
        with mock.patch.object(snapshot, "full_snapshot", return_value=snap):
            seen, text, number = snapshot.viewer_entry(False, False, viewer)
            shared = snapshot._shared[False]
        self.assertEqual([i["key"] for i in seen["desk"]], ["a"])
        self.assertIsNone(json.loads(text)["live_dialogue"])
        self.assertNotEqual(number, shared[4])
        self.assertNotIn("user:altro", text)


if __name__ == "__main__":
    unittest.main()
