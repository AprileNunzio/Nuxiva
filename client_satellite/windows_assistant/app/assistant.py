import logging
import os
import socket
import sys
import threading

import keyboard

from actions.executor import Executor
from app.conversation import Conversation
from autonomy import profile
from autonomy.brain import LocalBrain
from autonomy.memory import LocalMemory
from autonomy.router import Router
from autonomy.sync import Sync
from autonomy.vault import KeyFile, Vault
from app.errors import errors
from app import solar_launcher
from app.interface import Interface
from app import tvwindow
from app.voice import Voice
from backup.scheduler import BackupScheduler
from backup.snapshots import Snapshots
from compute.probe import OllamaProbe
from compute.idle import session_is_idle
from compute.relay import ComputeRelay
from connection import diagnose, tls
from connection.client import Client, ServerError, Unreachable
from connection import declare
from connection.devicekey import DeviceKey
from connection.heartbeat import Heartbeat
from connection.ledger_watch import LedgerWatch
from connection.peer import PeerListener
from connection.rediscover import Rediscovery
from connection.relocate import Relocator
from connection.inbox import Inbox
from connection.metrics import Sampler
from i18n.strings import t
from permissions import os_access
from permissions.catalog import Level
from permissions.gate import Gate
from permissions.policy import Policy
from screenshot import clipboard, smbauth
from screenshot.smbvault import Vault as ScreenshotVault
from screenshot.hotkey import PrintScreenHotkey
from screenshot.service import Service as Screenshots
from senses import places
from senses.windows import Focus
from settings import agent_name, autostart, paths, protect, shortcuts, store
from sync.documents_sync import DocumentsSync
from updates.updater import Updater

log = logging.getLogger("nuxiva")


class Assistant:
    def __init__(self, cfg: dict) -> None:
        self.cfg = cfg
        self.client = Client(cfg["server"], cfg["node_id"], cfg["token"], cfg["ca"], DeviceKey.load(cfg.get("key", "")))
        self.policy = Policy()
        self.ui = Interface(cfg, self._ui_actions())
        errors.attach(self.ui.root, lambda text: self.ui.dispatch.post(self.ui.note, text))
        self.gate = Gate(self.policy, lambda capability, request: self.ui.dispatch.call(self.ui.confirm, capability, request))
        self.focus = Focus()
        self.folders = places.folders()
        self.apps = places.installed_apps()
        self.snapshots = Snapshots()
        self.executor = self._executor()
        self.voice = Voice(self.client, cfg, self.policy, self.ui, self._security)
        self.has_server = self.voice.has_server
        self.ollama = OllamaProbe()
        self.hardware = profile.detect()
        keys = KeyFile(paths.DATA_DIR / "memory.key", protect.seal, protect.unseal)
        self.memory = LocalMemory(Vault(paths.DATA_DIR / "memory.vault", keys.load()))
        self.brain = LocalBrain(self.ollama, cfg, profile.recommend(self.hardware), self.memory)
        self.router = Router(self.client, self.brain, cfg, self.has_server, self.memory, Sync(self.client, self.memory))
        self.conversation = Conversation(self.client, self.executor, self.gate, self.policy, self.focus, self.ui,
                                         self.voice, self._environment, self.router)
        self.conversation.on_unauthorized = lambda: self.ui.dispatch.post(self.unpair, True)
        self.conversation.on_security = self._security
        self.voice.busy = self.conversation.busy.locked
        self.voice.on_transcript = lambda text, lang: self.conversation.ask(text, lang, spoken=True)
        self.sampler = Sampler()
        self.heartbeat = Heartbeat(self.client, self._report, self._on_reply,
                                   lambda: self.ui.dispatch.post(self.unpair, True), self._security, self.sampler.timed)
        self.relocator = Relocator(self.client, cfg, lambda: self.heartbeat.online, lambda saved: store.save(saved))
        self.peer = PeerListener(cfg["peer"], self.relocator.offer) if cfg.get("peer") else None
        self.rediscovery = Rediscovery(self.client, lambda: self.heartbeat.online, self.relocator.offer)
        self.ledger = (LedgerWatch(self.client, cfg["peer"], paths.DATA_DIR / "peer_ledger.chain", lambda: self.heartbeat.online,
                                   self.relocator.offer) if cfg.get("peer") else None)
        self.compute = ComputeRelay(
            self.client, self.gate, self.policy, lambda: self.ollama.read()["available"], session_is_idle,
        )
        self.inbox = Inbox(self.client, lambda actions: self.ui.dispatch.post(self._actions, actions))
        self.backup = BackupScheduler(cfg, self.snapshots, lambda text: self.ui.dispatch.post(self.ui.note, text))
        self.doc_sync = DocumentsSync(self.client, cfg, lambda text: self.ui.dispatch.post(self.ui.note, text))
        self.updater = Updater(lambda text: self.ui.dispatch.post(self.ui.note, text), self.quit)
        self.screenshots = Screenshots(paths.DATA_DIR / "screenshot-spool", lambda text, tone: self.ui.dispatch.post(self.ui.toast, text, tone),
                                       t, hotkey_factory=PrintScreenHotkey, clipboard=clipboard.copy, connect=smbauth.connect,
                                       vault=ScreenshotVault(paths.DATA_DIR / "screenshot-smb.bin", protect.seal, protect.unseal))
        self.conversation.screenshots = self.screenshots
        self.hotkeys: list = []
        if self.policy.tampered:
            self.ui.alert("⚠ Il file dei permessi era stato modificato fuori da NUXIVA: ho ripristinato i valori sicuri.")

    def _executor(self) -> Executor:
        return Executor(self.gate, [*self.folders.values(), *self.policy.folders], self.focus, self.apps, self.snapshots)

    def _ui_actions(self) -> dict:
        return {
            "ask": lambda text: self.conversation.ask(text), "listen": lambda: self.voice.listen(),
            "stop": lambda: self.conversation.stop(), "quit": self.quit, "is_muted": lambda: self.voice.mic.muted,
            "mute": lambda muted: self.voice.set_muted(muted), "save": lambda: store.save(self.cfg),
            "autostart": autostart.enabled, "fingerprint": lambda: tls.short(self.cfg["pin"]),
            "settings_saved": self._settings_saved, "unpair": self.unpair, "policy": lambda: self.policy,
            "permissions_changed": self._permissions_changed, "widgets": self.open_widgets,
            "open_solar": solar_launcher.launch, "solar_available": solar_launcher.available,
            "models": lambda: [m["name"] for m in self.ollama.read()["models"]], "hardware": lambda: self.hardware,
        }

    def _environment(self) -> dict:
        return {"folders": self.folders, "apps": sorted(self.apps)[:150], "extra_folders": self.policy.folders,
                "actions": sorted(self.executor.handlers), "research": True}

    def _report(self) -> dict:
        hw = {"os": "windows", "cores": self.hardware.cores, "ram_gb": self.hardware.ram_gb,
              "gpu": self.hardware.gpu_name, "vram_gb": self.hardware.vram_gb}
        return {"version": paths.VERSION, "hostname": socket.gethostname(), "hardware": hw, "metrics": self.sampler.sample(),
                "capabilities": [k for k, v in self.policy.summary().items() if v != "deny"][:12],
                "update": self.updater.report(), "announce": declare.declare({**declare.local_facts(self.cfg.get("voice", True)), "edge_inference": self.brain.ready()},
                                         profile.host_full(self.cfg)),
                "compute": {"ollama": {**self.ollama.read(), "shared": self.compute.sharing()}}}

    def _on_reply(self, reply: dict) -> None:
        if isinstance(reply.get("settings"), dict):
            self.screenshots.apply(reply["settings"], reply.get("screenshot_auth") if isinstance(reply.get("screenshot_auth"), dict) else None)
        if isinstance(reply.get("sync"), dict):
            self.doc_sync.apply_config(reply["sync"])
        self._agent_named(agent_name.clean(reply.get("assistant_name")))
        self.updater.apply_plan(reply.get("reconcile"))
        for command in reply.get("commands") or []:
            if command == "identify":
                self.ui.dispatch.post(self.ui.show_panel)
                self.voice.answer("Sono qui, su questo computer.", None, False)
            elif command == "restart":
                self.restart()
            elif command == "update":
                self.updater.check_now()
        if reply.get("actions"):
            self.ui.dispatch.post(self._actions, reply["actions"])

    def _agent_named(self, name: str) -> None:
        previous = self.cfg.get("agent_name", "")
        if not name or name == previous:
            return
        self.cfg["agent_name"] = name
        store.save(self.cfg)
        self.ui.dispatch.post(self.ui.set_agent_name, name)
        threading.Thread(target=shortcuts.sync, args=(previous, name), daemon=True, name="shortcuts").start()

    def _actions(self, actions: list) -> None:
        for action in actions[:4]:
            if not isinstance(action, dict) or action.get("type") != "tv":
                continue
            url = str(action.get("url") or "")
            if not tvwindow.trusted(url, self.cfg["server"]):
                log.warning("Finestra TV rifiutata: indirizzo non di NUXIVA (%s)", url[:80])
                continue
            tvwindow.open_window(url)
            self.ui.note(f"📺 {str(action.get('title') or 'TV')[:60]}")

    def open_widgets(self) -> None:
        threading.Thread(target=self._open_widgets, daemon=True, name="widgets").start()

    def _open_widgets(self) -> None:
        try:
            link = self.client.request("/api/nodes/display-link", {})
            tvwindow.open_window(tvwindow.widgets_url(self.cfg["server"], str(link.get("path") or "")), tvwindow.WIDGETS)
        except (ServerError, ValueError) as exc:
            log.warning("Widget non aperti: %s", exc)
            self.ui.dispatch.post(self.ui.alert, t("widgets.failed", reason=self._network_report(exc)))

    def _network_report(self, exc: Exception) -> str:
        if not isinstance(exc, Unreachable):
            return str(exc)
        try:
            return f"{exc}\n\n" + "\n".join(diagnose.probe(self.cfg["server"]))
        except OSError as probe_exc:
            log.warning("Diagnostica di rete fallita: %s", probe_exc)
            return str(exc)

    def _security(self, message: str) -> None:
        log.error(message)
        self.voice.stop()
        self.heartbeat.stop()
        self.ui.dispatch.post(self.ui.alert, f"🛑 {message}. Ricollega il PC solo se hai cambiato tu il certificato di NUXIVA.")

    def _bind_hotkeys(self) -> None:
        for handle in self.hotkeys:
            keyboard.remove_hotkey(handle)
        self.hotkeys = []
        try:
            self.hotkeys.append(keyboard.add_hotkey(self.cfg["hotkey"], lambda: self.ui.dispatch.post(self.voice.listen)))
        except ValueError as exc:
            self.ui.note(f"⚠ Tasti rapidi non validi ({self.cfg['hotkey']}): {exc}")
        self.hotkeys.append(keyboard.add_hotkey("esc", self.conversation.stop))

    def _settings_saved(self, start_with_windows: bool) -> None:
        store.save(self.cfg)
        autostart.set_enabled(start_with_windows)
        self._bind_hotkeys()
        self.ui.note("✓ Impostazioni salvate")

    def _permissions_changed(self, key: str, level) -> None:
        if key == "folders":
            self.executor = self._executor()
            self.conversation.executor = self.executor
        if key == "senses.microphone":
            self.voice.mic.muted = not self.voice.continuous()

    def _audit_access(self) -> None:
        wanted = [kind for kind, key in (("microphone", "senses.microphone"), ("webcam", "senses.webcam"))
                  if self.policy.level(key) is not Level.DENY]
        blocked = os_access.blocked(wanted)
        if "microphone" in wanted and self.voice.mic.error and "microphone" not in blocked:
            log.warning("Microfono non disponibile senza blocco di privacy: %s", self.voice.mic.error)
        for kind in blocked:
            self.ui.access_needed(kind)

    def start(self) -> None:
        self.ui.root.after(2500, self._audit_access)
        self.ui.start_tray(sys.executable)
        self.focus.start()
        self.voice.start()
        if self.has_server:
            self.heartbeat.start()
            self.rediscovery.start()
            if self.peer:
                self.peer.start()
            if self.ledger:
                self.ledger.start()
            self.inbox.start()
            self.compute.start()
            self.doc_sync.start()
        self.backup.start()
        self.updater.start()
        self.screenshots.start()
        self._bind_hotkeys()
        self.ui.run()

    def unpair(self, revoked: bool = False) -> None:
        from tkinter import messagebox
        if not revoked and not messagebox.askyesno("Nuxiva", "Scollegare questo PC da NUXIVA? Dovrai abbinarlo di nuovo."):
            return
        self.cfg.update(token="", pin="", ca="", key="", peer="")
        store.save(self.cfg)
        if revoked:
            messagebox.showwarning("Nuxiva", "Questo PC non è più autorizzato da NUXIVA. Riavvia l'assistente per abbinarlo di nuovo.")
        self.quit()

    def restart(self) -> None:
        self.voice.stop()
        os.execv(sys.executable, [sys.executable, *sys.argv])

    def quit(self) -> None:
        self.voice.stop()
        self.heartbeat.stop()
        self.rediscovery.stop()
        if self.peer:
            self.peer.stop()
        if self.ledger:
            self.ledger.stop()
        self.inbox.stop()
        self.compute.stop()
        self.doc_sync.stop()
        self.backup.stop()
        self.updater.stop()
        self.screenshots.stop()
        self.ui.quit()
        os._exit(0)
