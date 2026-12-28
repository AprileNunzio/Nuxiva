import unittest

from agenti.ear import mic_choice

LISTING = (
    "0\talsa_input.usb-046d_HD_Pro_Webcam_C920_2F323EDF-02.analog-stereo\tmodule-alsa-card.c\ts16le\tRUNNING\n"
    "1\talsa_output.pci-0000_00_1f.3.analog-stereo.monitor\tmodule-alsa-card.c\ts16le\tRUNNING\n"
    "2\talsa_input.usb-AOKEO_LCS_USB_Audio_000001760000-00.mono-fallback\tmodule-alsa-card.c\ts24le\tIDLE\n"
    "3\talsa_input.pci-0000_00_1f.3.analog-stereo\tmodule-alsa-card.c\ts16le\tIDLE\n"
)


class MicChoiceTest(unittest.TestCase):
    def setUp(self):
        self.names = mic_choice.parse(LISTING)

    def test_auto_prefers_dedicated_usb_over_webcam(self):
        self.assertIn("AOKEO", mic_choice.choose(self.names, "auto"))

    def test_user_preference_wins_when_present(self):
        wanted = self.names[0]
        self.assertEqual(mic_choice.choose(self.names, wanted), wanted)

    def test_unknown_preference_falls_back_to_auto(self):
        self.assertIn("AOKEO", mic_choice.choose(self.names, "sparita"))

    def test_monitor_is_never_chosen(self):
        self.assertIsNone(mic_choice.choose([n for n in self.names if n.endswith(".monitor")], "auto"))

    def test_unsafe_names_are_dropped(self):
        self.assertEqual(mic_choice.parse("0\tevil; rm -rf /\tx\n"), [])


if __name__ == "__main__":
    unittest.main()
