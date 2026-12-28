import sys
import time
import unittest

WINDOWS = sys.platform == "win32"


@unittest.skipUnless(WINDOWS, "solo Windows")
class TrayTest(unittest.TestCase):
    def test_icon_is_added_clicked_and_removed(self):
        from ui.tray import Tray, TrayEntry
        from ui.tray import win32 as w
        hits = []
        tray = Tray("Nuxiva", sys.executable, lambda: [TrayEntry("a", lambda: None), TrayEntry("")],
                    lambda: hits.append(1), lambda fn, *args: fn(*args))
        self.assertTrue(tray.start())
        self.assertTrue(tray._notify(w.NIM_MODIFY))
        w.user32.PostMessageW(tray.hwnd, w.WM_APP + 1, 0, w.WM_LBUTTONUP)
        time.sleep(0.4)
        self.assertEqual(hits, [1])
        tray.stop()
        time.sleep(0.4)
        self.assertFalse(tray._notify(w.NIM_MODIFY))


class SolarLauncherTest(unittest.TestCase):
    def test_missing_executable_is_reported(self):
        from app import solar_launcher
        from unittest import mock
        with mock.patch.object(solar_launcher, "executable", return_value=solar_launcher.SOLAR_RELATIVE / "absent"):
            self.assertFalse(solar_launcher.available())
            self.assertFalse(solar_launcher.launch())


if __name__ == "__main__":
    unittest.main()
