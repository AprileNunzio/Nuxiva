import ipaddress
import os
import re
import threading
import time
import uuid
from urllib.parse import quote, urlsplit, urlunsplit

from agenti.cameras import discovery, wizard_runner
from agenti.cameras.cameras import cameras
from agenti.cameras.netguard import HOST_RE
from state import store

TTL = 600.0
MAX_SESSIONS = 8
MAX_RUNNING = 3
FIELD_MAX = 128
ID_RE = re.compile(r"^[0-9a-f]{32}$")
TOKEN_RE = re.compile(r"^[\w.:+=-]{1,96}$")


class WizardError(Exception):
    def __init__(self, code: str, status: int = 400) -> None:
        super().__init__(code)
        self.code = code
        self.status = status


class Session:
    def __init__(self, owner: str, secret: tuple[str, str]) -> None:
        self.id = uuid.uuid4().hex
        self.owner = owner
        self.created = time.time()
        self.state = "running"
        self.stage = "guard"
        self.percent = 0
        self.result: dict | None = None
        self.error = ""
        self.secret: tuple[str, str] | None = secret

    def forget(self) -> None:
        self.secret = None

    def public(self) -> dict:
        out = {"id": self.id, "state": self.state, "stage": self.stage, "percent": self.percent, "error": self.error}
        if self.result is not None:
            out["result"] = self.result
        return out


def own_addresses() -> list[str]:
    found = {"127.0.0.1", discovery.own_address()}
    return sorted(a for a in found if a)


def networks() -> list[str]:
    raw = os.environ.get("NUXIVA_CAMERA_NETWORKS", "")
    return [n.strip() for n in raw.split(",") if n.strip()][:16]


def ip_literal(value: str) -> bool:
    try:
        ipaddress.ip_address(value)
    except ValueError:
        return False
    return True


def clean_request(host: str, user: str, password: str, port: int) -> dict:
    host = str(host or "").strip()
    user = str(user or "")
    password = str(password or "")
    if not host or len(host) > 253 or not (HOST_RE.match(host) or ip_literal(host)):
        raise WizardError("cam.input.invalid")
    if len(user) > FIELD_MAX or len(password) > FIELD_MAX or any(ord(c) < 32 or ord(c) == 127 for c in user + password):
        raise WizardError("cam.input.invalid")
    if not isinstance(port, int) or not 0 <= port <= 65535:
        raise WizardError("cam.input.invalid")
    return {"host": host, "port": port, "user": user, "password": password}


def with_credentials(uri: str, user: str, password: str) -> str:
    parts = urlsplit(uri)
    if not user:
        return uri
    auth = f"{quote(user, safe='')}:{quote(password, safe='')}@"
    return urlunsplit((parts.scheme, auth + parts.netloc, parts.path, parts.query, ""))


class Sessions:
    def __init__(self, runner=wizard_runner) -> None:
        self.lock = threading.Lock()
        self.items: dict[str, Session] = {}
        self.runner = runner

    def purge(self) -> None:
        now = time.time()
        with self.lock:
            for sid in [k for k, s in self.items.items() if now - s.created > TTL]:
                self.items.pop(sid).forget()

    def start(self, owner: str, host: str, user: str, password: str, port: int = 0, allow_basic: bool = False) -> Session:
        data = clean_request(host, user, password, port)
        if not self.runner.available():
            raise WizardError("cam.engine.missing", 503)
        self.purge()
        with self.lock:
            running = [s for s in self.items.values() if s.state == "running"]
            if len(running) >= MAX_RUNNING or len(self.items) >= MAX_SESSIONS:
                raise WizardError("cam.session.busy", 429)
            session = Session(owner, (data["user"], data["password"]))
            self.items[session.id] = session
        payload = {**data, "networks": networks(), "own_addrs": own_addresses(), "allow_basic_plain": bool(allow_basic)}
        threading.Thread(target=self._work, args=(session, payload), daemon=True).start()
        store.event("INFO", f"Ricerca guidata telecamera avviata da {owner}", "cameras")
        return session

    def _work(self, session: Session, payload: dict) -> None:
        def progress(event: dict) -> None:
            session.stage = str(event.get("stage", session.stage))
            session.percent = max(session.percent, int(event.get("percent", 0)))

        final = self.runner.run(payload, progress)
        payload["password"] = ""
        if session.state == "cancelled":
            return
        if "result" in final:
            session.result = final["result"]
            session.state = "done"
            session.percent = 100
        else:
            session.error = str(final.get("error", "cam.response.invalid"))
            session.state = "failed"
            session.forget()

    def get(self, sid: str, owner: str) -> Session:
        self.purge()
        session = self.items.get(sid) if ID_RE.match(sid or "") else None
        if session is None or session.owner != owner:
            raise WizardError("cam.session.unknown", 404)
        return session

    def cancel(self, sid: str, owner: str) -> None:
        session = self.get(sid, owner)
        session.state = "cancelled"
        session.forget()
        with self.lock:
            self.items.pop(sid, None)

    def commit(self, sid: str, owner: str, body: dict) -> dict:
        session = self.get(sid, owner)
        if session.state != "done" or session.result is None or session.secret is None:
            raise WizardError("cam.session.not_ready", 409)
        streams = {s["token"]: s for s in session.result.get("streams", [])}
        main = streams.get(str(body.get("main", "")))
        sub = streams.get(str(body.get("sub", ""))) if body.get("sub") else None
        if main is None or not TOKEN_RE.match(main["token"]):
            raise WizardError("cam.stream.none")
        user, password = session.secret
        record = {
            "name": body.get("name"),
            "kind": "onvif" if session.result.get("method") == "onvif" else "rtsp",
            "url": with_credentials(main["uri"], user, password),
            "preview_url": with_credentials(sub["uri"], user, password) if sub else "",
            "retention_min": body.get("retention_min", 5),
            "enabled": bool(body.get("enabled", True)),
            "record": bool(body.get("record", False)),
            "consent": bool(body.get("consent", False)),
            "room": str(body.get("room_id") or "")[:40],
            "brand": str(session.result.get("brand", ""))[:40],
        }
        try:
            created = cameras.add(record)
        except ValueError:
            raise WizardError("cam.input.invalid")
        self._place(created, session.result, record["room"])
        session.forget()
        with self.lock:
            self.items.pop(sid, None)
        return cameras._safe(created)

    @staticmethod
    def _place(camera: dict, result: dict, room_id: str) -> None:
        if not room_id:
            return
        from agenti.places.store import store as places
        caps = set(result.get("capabilities", []))
        senses = ["sees"] + (["hears"] if "audio_in" in caps else []) + (["speaks"] if "audio_out" in caps else [])
        try:
            places.place(f"camera:{camera['id']}", room_id, senses)
        except ValueError:
            raise WizardError("cam.room.unknown")


sessions = Sessions()
