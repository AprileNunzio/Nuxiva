import asyncio
import time
import unittest
from unittest import mock

from agenti.google import notify, triage


def mail(mid, subject="Ciao", labels=(), bulk=False, address="amico@example.org", age=10):
    return {"id": mid, "from": "Mittente", "subject": subject, "snippet": "testo", "at": time.time() - age,
            "labels": list(labels), "bulk": bulk, "address": address}


class ImportanceTest(unittest.TestCase):
    def test_labels_decide_first(self):
        self.assertEqual(triage.importance(mail("1", labels=["IMPORTANT"])), "important")
        self.assertEqual(triage.importance(mail("2", labels=["CATEGORY_PROMOTIONS"])), "noise")
        self.assertEqual(triage.importance(mail("3", labels=["CATEGORY_PROMOTIONS", "STARRED"])), "important")

    def test_bulk_headers_and_noreply_senders_are_noise(self):
        self.assertEqual(triage.importance(mail("1", bulk=True)), "noise")
        self.assertEqual(triage.importance(mail("2", address="no-reply@shop.example")), "noise")

    def test_urgent_subjects_are_important_even_from_unknown_senders(self):
        self.assertEqual(triage.importance(mail("1", subject="Scadenza fattura domani")), "important")
        self.assertEqual(triage.importance(mail("2", subject="Action required: verify your account")), "important")

    def test_plain_mail_is_normal(self):
        self.assertEqual(triage.importance(mail("1")), "normal")

    def test_modes_filter_as_described(self):
        noise, normal, important = mail("1", bulk=True), mail("2"), mail("3", labels=["IMPORTANT"])
        self.assertEqual([triage.wanted(m, "all") for m in (noise, normal, important)], [True, True, True])
        self.assertEqual([triage.wanted(m, "filtered") for m in (noise, normal, important)], [False, True, True])
        self.assertEqual([triage.wanted(m, "important") for m in (noise, normal, important)], [False, False, True])

    def test_unknown_mode_falls_back_to_filtered(self):
        with mock.patch.dict("os.environ", {"NUXIVA_MAIL_TRIAGE": "boh"}):
            self.assertEqual(triage.mode(), "filtered")
        with mock.patch.dict("os.environ", {"NUXIVA_MAIL_TRIAGE": "important"}):
            self.assertEqual(triage.mode(), "important")


class NotifierMailTest(unittest.TestCase):
    def run_mail(self, rounds):
        notifier = notify.Notifier()
        shown = []
        profile = {"slug": "ana"}
        session = mock.Mock()
        batches = iter(rounds)

        async def mails(limit=5):
            return 3, next(batches)

        session.mails = mails
        with mock.patch.object(notifier, "_show", lambda p, kind, data, key, ttl=0: shown.append(data)), \
                mock.patch.object(notify.identity, "first_name", return_value="Ana"), \
                mock.patch.object(notify.identity, "alone", return_value=True), \
                mock.patch("agenti.automations.bus.emit"):
            for _ in rounds:
                asyncio.run(notifier.mail(profile, session))
        return shown

    def test_promotions_are_not_announced_but_the_next_real_mail_is(self):
        promo = mail("p", subject="Offerta", labels=["CATEGORY_PROMOTIONS"])
        real = mail("r", subject="Pranzo domani?")
        shown = self.run_mail([[mail("old", age=999999)], [promo, mail("old", age=999999)], [real, promo, mail("old", age=999999)]])
        self.assertEqual([s["title"] for s in shown], ["Pranzo domani?"])

    def test_an_older_real_mail_hidden_behind_a_promotion_is_still_found(self):
        promo = mail("p", subject="Sconti", bulk=True)
        real = mail("r", subject="Preventivo")
        shown = self.run_mail([[mail("old", age=999999)], [promo, real, mail("old", age=999999)]])
        self.assertEqual([s["title"] for s in shown], ["Preventivo"])

    def test_first_look_ignores_stale_mail(self):
        self.assertEqual(self.run_mail([[mail("old", age=999999)]]), [])

    def test_first_look_announces_a_fresh_real_mail(self):
        self.assertEqual(len(self.run_mail([[mail("new", subject="Ciao Ana")]])), 1)


if __name__ == "__main__":
    unittest.main()
