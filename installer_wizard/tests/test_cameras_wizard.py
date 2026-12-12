import json
import os
import stat
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from agenti.cameras import ptz_auth, wizard, wizard_runner
from agenti.cameras.cameras import Cameras

RESULT = {
    "host": "192.168.1.20",
    "method": "onvif",
    "brand": "acme",
    "device": {"vendor": "Acme", "model": "C1", "firmware": "1", "serial": "S"},
    "streams": [
        {"token": "main", "name": "main", "role": "main", "uri": "rtsp://192.168.1.20:554/live/main", "codec": "h264", "width": 2560, "height": 1440, "fps": 25, "bitrate_kbps": 2048, "audio": True, "verified": True},
        {"token": "sub", "name": "sub", "role": "sub", "uri": "rtsp://192.168.1.20:554/live/sub", "codec": "h264", "width": 640, "height": 360, "fps": 15, "bitrate_kbps": 512, "audio": False, "verified": True},
    ],
    "capabilities": ["audio_in", "ptz"],
    "clock_skew_s": 0,
    "warnings": [],
}


class FakeRunner:
    def __init__(self, final, available=True):
        self.final = final
        self.ready = available
        self.payloads = []

    def available(self):
        return self.ready

    def run(self, payload, on_event):
        self.payloads.append(dict(payload))
        on_event({"stage": "onvif", "percent": 35})
        on_event({"stage": "done", "percent": 100})
        return self.final


def wait(sessions, sid, owner, state="running"):
    end = time.time() + 5
    while time.time() < end:
        found = sessions.get(sid, owner)
        if found.state != state:
            return found
        time.sleep(0.01)
    raise AssertionError("timeout")


class RegistryCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        patches = [mock.patch("agenti.cameras.cameras.CAM_DIR", Path(self.tmp.name)),
                   mock.patch("agenti.cameras.cameras.REGISTRY", mock.MagicMock(load=lambda: {}, save=lambda data: None))]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)
        self.registry = Cameras()
        patch = mock.patch.object(wizard, "cameras", self.registry)
        patch.start()
        self.addCleanup(patch.stop)


class SessionFlowTest(RegistryCase):
    def test_flow_never_exposes_or_stores_credentials_in_the_public_view(self):
        runner = FakeRunner({"result": RESULT})
        sessions = wizard.Sessions(runner)
        session = sessions.start("admin", "192.168.1.20", "admin", "p@ss word", 0)
        done = wait(sessions, session.id, "admin")
        self.assertEqual(done.state, "done")
        self.assertEqual(done.percent, 100)
        public = json.dumps(done.public())
        self.assertNotIn("p@ss", public)
        self.assertNotIn("admin:", public)
        self.assertEqual(runner.payloads[0]["password"], "p@ss word")
        self.assertIn("127.0.0.1", runner.payloads[0]["own_addrs"])

    def test_commit_builds_encoded_urls_and_hides_them_afterwards(self):
        sessions = wizard.Sessions(FakeRunner({"result": RESULT}))
        session = sessions.start("admin", "192.168.1.20", "admin", "p@ss word", 0)
        wait(sessions, session.id, "admin")
        row = sessions.commit(session.id, "admin", {"name": "Garden", "main": "main", "sub": "sub", "retention_min": 15, "record": True, "consent": True})
        stored = list(self.registry.items.values())[0]
        self.assertEqual(stored["url"], "rtsp://admin:p%40ss%20word@192.168.1.20:554/live/main")
        self.assertEqual(stored["preview_url"], "rtsp://admin:p%40ss%20word@192.168.1.20:554/live/sub")
        self.assertEqual((stored["kind"], stored["brand"], stored["retention_min"]), ("onvif", "acme", 15))
        self.assertNotIn("url", row)
        self.assertNotIn("preview_url", row)
        self.assertTrue(row["recording"])
        with self.assertRaises(wizard.WizardError):
            sessions.get(session.id, "admin")

    def test_failed_session_reports_code_and_drops_secret(self):
        sessions = wizard.Sessions(FakeRunner({"error": "cam.auth.failed"}))
        session = sessions.start("admin", "192.168.1.20", "admin", "wrong", 0)
        done = wait(sessions, session.id, "admin")
        self.assertEqual((done.state, done.error), ("failed", "cam.auth.failed"))
        self.assertIsNone(done.secret)
        with self.assertRaises(wizard.WizardError) as raised:
            sessions.commit(session.id, "admin", {"main": "main"})
        self.assertEqual(raised.exception.code, "cam.session.not_ready")

    def test_other_users_cannot_touch_a_session(self):
        sessions = wizard.Sessions(FakeRunner({"result": RESULT}))
        session = sessions.start("alice", "192.168.1.20", "u", "p", 0)
        with self.assertRaises(wizard.WizardError) as raised:
            sessions.get(session.id, "bob")
        self.assertEqual(raised.exception.status, 404)

    def test_unknown_stream_and_bad_ids_are_refused(self):
        sessions = wizard.Sessions(FakeRunner({"result": RESULT}))
        session = sessions.start("admin", "192.168.1.20", "u", "p", 0)
        wait(sessions, session.id, "admin")
        with self.assertRaises(wizard.WizardError):
            sessions.commit(session.id, "admin", {"name": "x", "main": "../../etc"})
        with self.assertRaises(wizard.WizardError):
            sessions.get("not-an-id", "admin")

    def test_cancel_removes_the_session(self):
        sessions = wizard.Sessions(FakeRunner({"result": RESULT}))
        session = sessions.start("admin", "192.168.1.20", "u", "p", 0)
        sessions.cancel(session.id, "admin")
        with self.assertRaises(wizard.WizardError):
            sessions.get(session.id, "admin")

    def test_sessions_expire(self):
        sessions = wizard.Sessions(FakeRunner({"result": RESULT}))
        session = sessions.start("admin", "192.168.1.20", "u", "p", 0)
        wait(sessions, session.id, "admin")
        session.created -= wizard.TTL + 1
        with self.assertRaises(wizard.WizardError):
            sessions.get(session.id, "admin")

    def test_running_limit_and_missing_engine(self):
        blocker = mock.MagicMock()
        blocker.available.return_value = True
        blocker.run.side_effect = lambda payload, on_event: time.sleep(0.5) or {"result": RESULT}
        sessions = wizard.Sessions(blocker)
        for _ in range(wizard.MAX_RUNNING):
            sessions.start("admin", "192.168.1.20", "u", "p", 0)
        with self.assertRaises(wizard.WizardError) as raised:
            sessions.start("admin", "192.168.1.20", "u", "p", 0)
        self.assertEqual(raised.exception.status, 429)
        missing = wizard.Sessions(FakeRunner({}, available=False))
        with self.assertRaises(wizard.WizardError) as raised:
            missing.start("admin", "192.168.1.20", "u", "p", 0)
        self.assertEqual(raised.exception.code, "cam.engine.missing")


class ApiTest(RegistryCase):
    def setUp(self):
        super().setUp()
        from fastapi import FastAPI
        from starlette.testclient import TestClient
        from access import require_admin
        from agenti.cameras import wizard_api
        self.sessions = wizard.Sessions(FakeRunner({"result": RESULT}))
        patch = mock.patch.object(wizard_api, "sessions", self.sessions)
        patch.start()
        self.addCleanup(patch.stop)
        app = FastAPI()
        app.dependency_overrides[require_admin] = lambda: "admin"
        app.include_router(wizard_api.router)
        self.client = TestClient(app)

    def test_full_http_flow(self):
        started = self.client.post("/api/cameras/wizard/sessions", json={"host": "192.168.1.20", "user": "u", "password": "p"})
        self.assertEqual(started.status_code, 200)
        sid = started.json()["id"]
        wait(self.sessions, sid, "admin")
        status = self.client.get(f"/api/cameras/wizard/sessions/{sid}").json()
        self.assertEqual(status["state"], "done")
        self.assertNotIn("password", json.dumps(status))
        created = self.client.post(f"/api/cameras/wizard/sessions/{sid}/commit", json={"name": "Door", "main": "main"})
        self.assertEqual(created.status_code, 200)
        self.assertEqual(created.json()["name"], "Door")
        self.assertEqual(self.client.delete(f"/api/cameras/wizard/sessions/{sid}").status_code, 404)

    def test_errors_carry_machine_codes(self):
        bad = self.client.post("/api/cameras/wizard/sessions", json={"host": "a;b", "user": "u", "password": "p"})
        self.assertEqual((bad.status_code, bad.json()["detail"]), (400, {"code": "cam.input.invalid"}))
        self.assertEqual(self.client.post("/api/cameras/wizard/sessions", content="[1]").status_code, 400)
        self.assertEqual(self.client.get("/api/cameras/wizard/sessions/" + "0" * 32).status_code, 404)


class InputTest(unittest.TestCase):
    def test_hostile_input_is_refused(self):
        for host, user, password, port in [("", "u", "p", 0), ("a b", "u", "p", 0), ("a;b", "u", "p", 0), ("10.0.0.1", "u\n", "p", 0),
                                           ("10.0.0.1", "u", "x" * 200, 0), ("10.0.0.1", "u", "p", 70000), ("10.0.0.1", "u", "p", "80")]:
            with self.assertRaises(wizard.WizardError, msg=(host, user, port)):
                wizard.clean_request(host, user, password, port)
        self.assertEqual(wizard.clean_request("cam-1.local", "u", "p", 8080)["host"], "cam-1.local")
        self.assertEqual(wizard.clean_request("fd00::5", "u", "p", 0)["host"], "fd00::5")


class RunnerTest(unittest.TestCase):
    def script(self, body):
        folder = tempfile.mkdtemp()
        self.addCleanup(lambda: __import__("shutil").rmtree(folder, ignore_errors=True))
        path = Path(folder) / "fake"
        path.write_text(f"#!{sys.executable}\n{body}\n")
        path.chmod(path.stat().st_mode | stat.S_IEXEC)
        return path

    def test_parses_events_and_result(self):
        path = self.script("import json,sys\nr=json.load(sys.stdin)\nprint(json.dumps({'event':{'stage':'guard','percent':5}}))\nprint('noise')\nprint(json.dumps({'result':{'host':r['host']}}))")
        events = []
        out = wizard_runner.run({"host": "10.0.0.1"}, events.append, path)
        self.assertEqual(out, {"result": {"host": "10.0.0.1"}})
        self.assertEqual(events, [{"stage": "guard", "percent": 5}])

    def test_reports_codes_for_missing_binary_and_silent_exit(self):
        self.assertEqual(wizard_runner.run({}, lambda e: None, Path("/nonexistent/bin")), {"error": "cam.engine.missing"})
        silent = self.script("import sys\nsys.stdin.read()")
        self.assertEqual(wizard_runner.run({}, lambda e: None, silent), {"error": "cam.response.invalid"})


class WsSecurityTest(unittest.TestCase):
    def test_digest_matches_the_specification_vector(self):
        import base64
        nonce = base64.b64decode("LKqI6G/AikKCQrN0zqZFlg==")
        self.assertEqual(ptz_auth.digest(nonce, "2010-09-16T07:50:45Z", "userpassword"), "tuOSpGlFlIXsozq4HFNeeGeFLEI=")

    def test_header_escapes_the_username(self):
        text = ptz_auth.header('a"<b', "p", nonce=b"0" * 16, now=0)
        self.assertNotIn('a"<b', text)
        self.assertIn("1970-01-01T00:00:00Z", text)


class PtzHonestyTest(unittest.TestCase):
    def test_failures_are_reported_as_failures(self):
        from agenti.cameras.ptz import PtzController
        controller = PtzController()
        cam = {"id": "c", "kind": "onvif", "url": "rtsp://admin:pw@192.168.1.100:554/live"}
        with mock.patch("urllib.request.urlopen", side_effect=OSError("refused")):
            result = controller._send_network_ptz(cam, 0.1, 0.1, 0.0, 0.5)
        self.assertEqual(result, {"ok": False, "error": "ptz_failed"})
        loopback = {"id": "c", "kind": "onvif", "url": "rtsp://127.0.0.1:554/live"}
        with mock.patch("urllib.request.urlopen") as sent:
            result = controller._send_network_ptz(loopback, 0.1, 0.1, 0.0, 0.5)
        self.assertEqual(result["error"], "ptz_unavailable")
        sent.assert_not_called()


if __name__ == "__main__":
    unittest.main()
