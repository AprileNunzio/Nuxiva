import time

from state import store

from agenti.desktop.moves import MoveGuard
from agenti.desktop.surfaces import clean_surface, surfaces

ALIVE = 30
ROLES = ("agent", "work", "visual")
PERSON = "person"
WORK = frozenset({"repair_workbench", "code_view", "git_diff", "kanban_board", "document_viewer", "lavagna", "cicd_tracker",
                  "docker_matrix", "studio_3d", "viewer_3d", "molecule_viewer", "thinking_tree", "text_long", "rag_sources", "system_monitor",
                  "net_topology", "firewall_logs", "os_networks", "ssh_sessions", "port_scanner", "usb_monitor", "active_tasks",
                  "expert_work", "vram_allocator", "context_window", "api_costs"})
VISUAL = frozenset({"diorama", "chess_3d", "cam_stream", "live_cam", "tv_player", "karaoke", "audio_spectrum", "energy_chart",
                    "f1_race", "hockey_match", "sport_match", "sport_table"})


def role_of(item: dict) -> str:
    declared = item.get("screen_role")
    if declared in ROLES or declared == PERSON:
        return declared
    wid = item.get("id")
    return "work" if wid in WORK else "visual" if wid in VISUAL else "agent"


def configured_roles() -> dict[int, str]:
    disp = getattr(store, "display_settings", None)
    raw = disp.get("screen_roles") if isinstance(disp, dict) else None
    out = {}
    for k, v in (raw or {}).items() if isinstance(raw, dict) else ():
        try:
            n = int(k)
        except (TypeError, ValueError):
            continue
        if 0 <= n <= 16 and v in ROLES:
            out[n] = v
    return out


def has_physical_screen() -> bool:
    import glob
    import os

    if os.environ.get("NUXIVA_KIOSK_FORCE") == "1":
        return True

    connectors = glob.glob("/sys/class/drm/card*-*/status")
    if connectors:
        for c in connectors:
            try:
                with open(c, "r", encoding="utf-8", errors="ignore") as f:
                    if f.read().strip().lower() == "connected":
                        return True
            except OSError:
                pass
        return False
    if os.path.exists("/sys/class/graphics/fb0") or os.path.exists("/dev/fb0"):
        return True
    if os.name != "posix":
        return True
    return False


class Screens:
    def __init__(self) -> None:
        self.seen: dict[int, dict] = {}
        self.last: list[int] = []
        self.clients: dict[str, dict] = {}
        self.guard = MoveGuard()

    def perf(self, client: str, n: int, local: bool, w: int, h: int, text: str) -> None:
        now = time.time()
        self.clients[f"{client}#{n}"] = {"client": "questo server" if local else client, "screen": n,
                                         "size": f"{w}x{h}", "perf": text, "at": now}
        self.clients = {k: v for k, v in self.clients.items() if now - v["at"] < ALIVE * 4}
        store.displays = [{k: v for k, v in c.items() if k != "at"} for c in self.clients.values()]

    def hello(self, n: int, x: int, w: int, h: int, local: bool = False, ear: str = "", surface: dict | None = None,
              capacity: int = 0) -> bool:
        known = set(s["n"] for s in self.active())
        previous = self.seen.get(n, {})
        if previous.get("local") and not local and time.time() - previous.get("at", 0) < ALIVE:
            return False
        described = clean_surface(surface) if isinstance(surface, dict) else previous.get("surface") or clean_surface({"width": w, "height": h})
        self.seen[n] = {"n": n, "x": x, "w": w, "h": h, "local": local, "ear": ear, "surface": described, "at": time.time(),
                        "capacity": max(0, int(capacity))}
        self.publish()
        return n not in known or previous.get("capacity", 0) != max(0, int(capacity))

    def active(self) -> list[dict]:
        now = time.time()
        live = [{k: v for k, v in s.items() if k != "at"} for s in self.seen.values() if now - s["at"] < ALIVE]
        return sorted(live, key=lambda s: (s["x"], s["n"]))

    def publish(self) -> None:
        store.screens = surfaces.annotate(self.active())

    def capacity(self, n: int) -> int:
        entry = self.seen.get(n) or {}
        return int(entry.get("capacity") or 0) if time.time() - entry.get("at", 0) < ALIVE else 0

    def numbers(self) -> list[int]:
        return [s["n"] for s in self.active()] or [0]

    def changed(self) -> bool:
        return self.numbers() != self.last

    def roles(self, numbers: list[int] | None = None) -> dict[int, str]:
        screens = numbers or self.numbers()
        main = 0 if 0 in screens else screens[0]
        fixed = configured_roles()
        auto = iter(("work", "visual"))
        out = {}
        for n in screens:
            if n in fixed:
                out[n] = fixed[n]
            elif n == main:
                out[n] = "agent"
            else:
                out[n] = next(auto, "work")
        return out

    def screen_for_role(self, role: str, numbers: list[int] | None = None) -> int:
        screens = numbers or self.numbers()
        roles = self.roles(screens)
        main = 0 if 0 in screens else screens[0]
        fallback = {"visual": ("visual", "work"), "work": ("work", "visual")}.get(role, (role,))
        for wanted in fallback:
            for n in screens:
                if roles.get(n) == wanted and (n != main or wanted == "agent"):
                    return n
        return main

    def assign(self, items: list[dict], wanted: dict, session_mode: str = "shared") -> list[dict]:
        screens = self.last = self.numbers()
        main = 0 if 0 in screens else screens[0]
        others = [n for n in screens if n != main]
        load = {n: 0 for n in screens}
        self.publish()

        def lightest() -> int:
            return min(others, key=lambda n: (load[n], others.index(n)))

        for it in items:
            if it.get("takeover") or it.get("urgent") or (session_mode == "shared" and not others):
                it["screen"] = -1
                continue
            if it.get("overlay"):
                it["screen"] = main
                continue
            pref = wanted.get(it["id"])
            role = role_of(it)
            if pref in load:
                it["screen"] = pref
            elif not others or role == PERSON:
                it["screen"] = main
            elif role != "agent":
                it["screen"] = self.screen_for_role(role, screens)
            else:
                it["screen"] = lightest()
            key = str(it.get("key") or it.get("id") or "")[:256]
            if key:
                it["screen"] = self.guard.decide(key, it["screen"], "user" if pref in load else "planner", screens)
            load[it["screen"]] += 1
        self.guard.forget([str(i.get("key") or i.get("id") or "")[:256] for i in items])
        return items

screens = Screens()
