import ctypes
import logging
import threading
from ctypes import wintypes
from dataclasses import dataclass
from typing import Callable

from ui.tray import win32 as w

log = logging.getLogger("nuxiva.tray")
CLASS_NAME = "NuxivaTrayWindow"
CALLBACK = w.WM_APP + 1
ICON_ID = 1
FIRST_COMMAND = 1000


@dataclass(frozen=True)
class TrayEntry:
    label: str
    action: Callable[[], None] | None = None
    checked: bool = False

    @property
    def separator(self) -> bool:
        return self.action is None


class Tray:
    def __init__(self, tooltip: str, icon_path: str, entries: Callable[[], list[TrayEntry]],
                 on_activate: Callable[[], None], post: Callable[..., None]) -> None:
        self.tooltip, self.icon_path, self.entries, self.on_activate, self.post = tooltip, icon_path, entries, on_activate, post
        self.hwnd = None
        self.ready = threading.Event()
        self.thread: threading.Thread | None = None
        self.proc = w.WNDPROC(self._proc)
        self.created_message = w.user32.RegisterWindowMessageW("TaskbarCreated")
        self.icon = None

    def start(self) -> bool:
        self.thread = threading.Thread(target=self._loop, name="nuxiva-tray", daemon=True)
        self.thread.start()
        return self.ready.wait(5) and self.hwnd is not None

    def stop(self) -> None:
        if self.hwnd:
            w.user32.PostMessageW(self.hwnd, w.WM_CLOSE, 0, 0)

    def _loop(self) -> None:
        try:
            self._create()
        except OSError as exc:
            log.error("Icona nell'area di notifica non creata: %s", exc)
            self.ready.set()
            return
        self.ready.set()
        message = wintypes.MSG()
        while w.user32.GetMessageW(ctypes.byref(message), None, 0, 0) > 0:
            w.user32.TranslateMessage(ctypes.byref(message))
            w.user32.DispatchMessageW(ctypes.byref(message))

    def _create(self) -> None:
        instance = w.kernel32.GetModuleHandleW(None)
        wc = w.WNDCLASS()
        wc.lpfnWndProc, wc.hInstance, wc.lpszClassName = self.proc, instance, CLASS_NAME
        w.user32.RegisterClassW(ctypes.byref(wc))
        self.hwnd = w.user32.CreateWindowExW(0, CLASS_NAME, CLASS_NAME, 0, 0, 0, 0, 0, None, None, instance, None)
        if not self.hwnd:
            raise ctypes.WinError(ctypes.get_last_error())
        self.icon = self._load_icon()
        self._notify(w.NIM_ADD)
        data = self._data()
        data.uVersion = w.NOTIFYICON_VERSION_4
        w.shell32.Shell_NotifyIconW(w.NIM_SETVERSION, ctypes.byref(data))

    def _load_icon(self):
        large, small = wintypes.HICON(), wintypes.HICON()
        if w.shell32.ExtractIconExW(self.icon_path, 0, ctypes.byref(large), ctypes.byref(small), 1) > 0 and (small or large):
            return small or large
        return w.user32.LoadIconW(None, ctypes.cast(w.IDI_APPLICATION, wintypes.LPCWSTR))

    def _data(self) -> w.NOTIFYICONDATA:
        data = w.NOTIFYICONDATA()
        data.cbSize = ctypes.sizeof(w.NOTIFYICONDATA)
        data.hWnd, data.uID = self.hwnd, ICON_ID
        data.uFlags = w.NIF_MESSAGE | w.NIF_ICON | w.NIF_TIP
        data.uCallbackMessage, data.hIcon = CALLBACK, self.icon
        data.szTip = self.tooltip[: w.TIP_LENGTH - 1]
        return data

    def _notify(self, command: int) -> bool:
        return bool(w.shell32.Shell_NotifyIconW(command, ctypes.byref(self._data())))

    def _proc(self, hwnd, message, wparam, lparam):
        if message == CALLBACK:
            self._on_icon(lparam & 0xFFFF)
            return 0
        if message == self.created_message:
            self._notify(w.NIM_ADD)
            return 0
        if message == w.WM_CLOSE:
            self._notify(w.NIM_DELETE)
            w.user32.DestroyWindow(hwnd)
            return 0
        if message == w.WM_DESTROY:
            w.user32.PostQuitMessage(0)
            return 0
        return w.user32.DefWindowProcW(hwnd, message, wparam, lparam)

    def _on_icon(self, event: int) -> None:
        if event in (w.WM_LBUTTONUP, w.WM_LBUTTONDBLCLK):
            self.post(self.on_activate)
        elif event in (w.WM_RBUTTONUP, 0x7B):
            self._menu()

    def _menu(self) -> None:
        entries = self.entries()
        menu = w.user32.CreatePopupMenu()
        for index, entry in enumerate(entries):
            if entry.separator and not entry.label:
                w.user32.AppendMenuW(menu, w.MF_SEPARATOR, 0, None)
            else:
                flags = w.MF_STRING | (w.MF_CHECKED if entry.checked else 0)
                w.user32.AppendMenuW(menu, flags, FIRST_COMMAND + index, entry.label)
        point = wintypes.POINT()
        w.user32.GetCursorPos(ctypes.byref(point))
        w.user32.SetForegroundWindow(self.hwnd)
        chosen = w.user32.TrackPopupMenu(menu, w.TPM_RETURNCMD | w.TPM_RIGHTBUTTON, point.x, point.y, 0, self.hwnd, None)
        w.user32.PostMessageW(self.hwnd, w.WM_NULL, 0, 0)
        w.user32.DestroyMenu(menu)
        index = chosen - FIRST_COMMAND
        if 0 <= index < len(entries) and entries[index].action:
            self.post(entries[index].action)
