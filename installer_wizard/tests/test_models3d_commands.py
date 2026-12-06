import unittest

from agenti.models3d import commands


def subject(text: str) -> str | None:
    m = commands.CREATE_MODEL.search(text) or commands.CREATE.search(text) or commands.CREATE_CAD.search(text)
    if not m:
        return None
    raw = m.groupdict().get("what") or m.groupdict().get("what_alt") or ""
    return raw.strip(" ?.!")


class Create3dTest(unittest.TestCase):
    def test_all_phrasings_create(self):
        cases = {
            "mi crei un martello 3d?": "martello",
            "creami un martello in 3D": "martello",
            "puoi crearmi una tazza 3d": "tazza",
            "mi faresti una sedia in 3d": "sedia",
            "fammi un cacciavite in tre dimensioni": "cacciavite",
            "disegnami una chiave inglese 3d": "chiave inglese",
            "mi progetti un vaso tridimensionale": "vaso",
            "realizza per favore un cubo in 3d": "cubo",
            "crea un modello 3d di una lampada": "lampada",
            "Usa il CAD per creare un ingranaggio cilindrico con 20 denti": "ingranaggio cilindrico con 20 denti",
            "progetta una staffa di supporto al CAD": "staffa di supporto",
            "crea un modello CAD di una puleggia": "puleggia",
        }
        for text, want in cases.items():
            self.assertEqual(subject(text), want, text)

    def test_past_or_unrelated_do_not_create(self):
        for text in ["ho creato un cubo in 3d ieri", "che tempo fa domani", "creami un file di testo",
                     "il martello che hai disegnato in 3d"]:
            self.assertIsNone(subject(text), text)

    def test_recognizes_cad_and_yields_multidisciplinary_projects_to_agency(self):
        self.assertTrue(commands.recognizes("Usa il CAD per creare un ingranaggio cilindrico con 20 denti"))
        self.assertFalse(commands.recognizes("Progetta un braccio robotico a 4 assi dalla progettazione meccanica all'impianto elettrico fino al codice di controllo"))


if __name__ == "__main__":
    unittest.main()
