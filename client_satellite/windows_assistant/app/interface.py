import time
import tkinter as tk

import customtkinter as ctk

from i18n.strings import t
from settings import agent_name
from permissions.catalog import Capability
from permissions.gate import Answer, Request
from ui import confirm_view, theme
from ui.access_view import AccessWindow
from ui.dispatcher import Dispatcher
from ui.orb import Orb
from ui.panel import Panel
from ui.permissions_view import PermissionsWindow
from ui.settings_view import SettingsWindow
from ui.tray import Tray, TrayEntry


class Interface:
    def __init__(self, cfg: dict, actions: dict) -> None:
        self.cfg, self.actions = cfg, actions
        self.root = ctk.CTk()
        self.root.withdraw()
        self.root.title(agent_name.display(cfg.get("agent_name", "")))
        self.scale = theme.scale_of(self.root)
        self.dispatch = Dispatcher(self.root)
        self.muted = tk.BooleanVar(value=False)
        self.orb = Orb(self.root, self.scale, (cfg.get("orb_x"), cfg.get("orb_y")), self.toggle_panel, self._orb_moved,
                       self._menu)
        self.panel = Panel(self.root, self.scale, cfg["hotkey"],
                           {"ask": actions["ask"], "listen": actions["listen"], "stop": actions["stop"],
                            "settings": self.open_settings, "permissions": self.open_permissions,
                            "widgets": actions["widgets"]}, cfg.get("agent_name", ""))
        self.root.after(1000, self._autohide)
        self.tray = None

    def start_tray(self, icon_path: str) -> bool:
        self.tray = Tray(t("tray.tooltip"), icon_path, self._tray_entries, self.toggle_panel, self.dispatch.post)
        return self.tray.start()

    def _tray_entries(self) -> list:
        self.muted.set(self.actions["is_muted"]())
        entries = [TrayEntry(t("menu.open"), self.toggle_panel), TrayEntry(t("menu.listen"), self.actions["listen"])]
        if self.actions["solar_available"]():
            entries.append(TrayEntry(t("menu.solar"), self.actions["open_solar"]))
        entries += [TrayEntry(t("menu.widgets"), self.actions["widgets"]),
                    TrayEntry(t("menu.mute"), lambda: self.actions["mute"](not self.muted.get()), self.muted.get()),
                    TrayEntry(""), TrayEntry(t("menu.permissions"), self.open_permissions),
                    TrayEntry(t("menu.settings"), self.open_settings), TrayEntry(""), TrayEntry(t("menu.quit"), self.actions["quit"])]
        return entries

    def _menu(self) -> list:
        self.muted.set(self.actions["is_muted"]())
        return [(t("menu.open"), self.toggle_panel), (t("menu.listen"), self.actions["listen"]),
                (t("menu.widgets"), self.actions["widgets"]),
                (t("menu.mute"), self.muted, lambda: self.actions["mute"](self.muted.get())), None,
                (t("menu.permissions"), self.open_permissions), (t("menu.settings"), self.open_settings),
                (t("menu.quit"), self.actions["quit"])]

    def _orb_moved(self, finished: bool) -> None:
        if self.panel.visible:
            self.panel.place(self.orb.x, self.orb.y, self.orb.size)
        if finished:
            self.cfg["orb_x"], self.cfg["orb_y"] = self.orb.x, self.orb.y
            self.actions["save"]()

    def _autohide(self) -> None:
        self.root.after(1000, self._autohide)
        if self.orb.state == "idle" and self.panel.idle_too_long():
            self.panel.hide()

    def set_agent_name(self, name: str) -> None:
        self.cfg["agent_name"] = name
        self.root.title(agent_name.display(name))
        self.panel.set_agent(name)

    def run(self) -> None:
        self.root.mainloop()

    def quit(self) -> None:
        if self.tray:
            self.tray.stop()
        self.root.quit()

    def set_state(self, state: str) -> None:
        self.orb.state = state
        self.panel.set_state(state)

    def set_level(self, level: float) -> None:
        self.orb.level = level

    def show_panel(self, focus: bool = False) -> None:
        self.panel.place(self.orb.x, self.orb.y, self.orb.size)
        self.panel.show(focus)

    def hide_panel(self) -> None:
        if self.panel.visible:
            self.panel.hide()
            self.root.update_idletasks()

    def toast(self, text: str, tone: str = "ok") -> None:
        self.show_panel()
        self.panel.last_activity = time.time()
        self.panel.note(text, {"ok": theme.GREEN, "warn": theme.AMBER, "error": theme.RED}.get(tone, theme.DIM))

    def toggle_panel(self) -> None:
        if self.panel.visible:
            self.panel.hide()
        else:
            self.show_panel(focus=True)

    def say(self, who: str, text: str, long: str = "") -> None:
        self.panel.bubble(who, text, long)

    def note(self, text: str, color: str = theme.DIM) -> None:
        self.panel.note(text, color)

    def alert(self, text: str) -> None:
        self.show_panel()
        self.panel.note(text, theme.AMBER)
        self.set_state("alert")

    def confirm(self, capability: Capability, request: Request) -> Answer:
        self.show_panel()
        self.panel.last_activity = time.time()
        return confirm_view.ask(self.root, capability, request)

    def open_settings(self) -> None:
        SettingsWindow(self.root, self.cfg, self.actions["autostart"](), self.actions["fingerprint"](),
                       {"permissions": self.open_permissions, "unpair": self.actions["unpair"],
                        "saved": self.actions["settings_saved"], "models": self.actions["models"],
                        "hardware": self.actions["hardware"]})

    def access_needed(self, kind: str) -> None:
        AccessWindow(self.root, kind)

    def open_permissions(self) -> None:
        PermissionsWindow(self.root, self.actions["policy"](), self.actions["permissions_changed"])
