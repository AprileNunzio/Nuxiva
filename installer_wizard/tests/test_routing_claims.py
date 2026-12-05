import unittest
from unittest import mock

from agenti.actions import router
from agenti.agency import commands as agency
from agenti.google import commands as google


class RoutingClaimsTest(unittest.TestCase):
    def test_bare_acknowledgements_count_as_promises(self):
        for reply in ("Subito, signore.", "Certo!", "Right away, sir."):
            self.assertTrue(router.promised(reply), reply)
        self.assertFalse(router.promised("Il tuo cane si chiama Rex."))

    def test_agency_claims_its_own_requests(self):
        self.assertTrue(agency.recognizes("a che punto è il progetto dell'armatura?"))
        self.assertFalse(agency.recognizes("che tempo fa oggi?"))

    def test_google_does_not_claim_soft_requests_without_a_linked_account(self):
        text = "ricordami di bere un bicchiere d'acqua tra 10 minuti"
        with mock.patch.object(google, "_linked", return_value=False):
            self.assertFalse(google.recognizes(text))
            self.assertTrue(google.recognizes("leggi le mie ultime mail"))
        with mock.patch.object(google, "_linked", return_value=True):
            self.assertTrue(google.recognizes(text))


if __name__ == "__main__":
    unittest.main()
