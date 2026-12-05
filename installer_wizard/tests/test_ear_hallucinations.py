import unittest

try:
    from agenti.ear import stt
except Exception:  # the recogniser needs audio libraries that some test hosts lack
    stt = None


@unittest.skipIf(stt is None, "modulo di trascrizione non disponibile")
class SubtitleHallucinationTest(unittest.TestCase):
    def test_subtitle_credits_heard_in_noise_are_discarded(self):
        for text in ("Sottotitoli e revisione a cura di QTSS.", "Sottotitoli creati dalla comunità Amara.org",
                     "Buon appetito! Sottotitoli a cura di QTSS", "Thanks for watching!"):
            with self.subTest(text=text):
                self.assertTrue(stt.hallucination(text))

    def test_real_requests_are_kept(self):
        for text in ("accendi la luce del salotto", "metti i sottotitoli al film per favore",
                     "Riuscite a toglierlo? Sottotitoli e revisione a cura di QTSS"):
            with self.subTest(text=text):
                self.assertFalse(stt.hallucination(text))


if __name__ == "__main__":
    unittest.main()
