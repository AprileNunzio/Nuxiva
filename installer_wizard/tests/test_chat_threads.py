import asyncio
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.brain import priority
from agenti.chat import threads
from agenti.chat.threads import router
from agenti.chat.threads.router import Project
from agenti.chat.threads.store import ThreadStore

PIZZA = Project("sito-web-pizzeria-napoli-f11115", "Sito Web Pizzeria Napoli", "running", 40, 9, 22)
ARMOR = Project("progetto-armatura-medievale-a5edf5", "Progetto Armatura Medievale Indossabile", "running", 10, 2, 15)


class ThreadsCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.store = ThreadStore(Path(self.tmp.name))
        self.patches = [mock.patch.object(threads, "store", self.store),
                        mock.patch.dict(threads._projects, {"at": float("inf"), "items": [PIZZA, ARMOR]}),
                        mock.patch.object(threads, "background", lambda coro: coro.close()),
                        mock.patch.object(threads, "owner_of", lambda device: f"device:{device}")]
        for p in self.patches:
            p.start()
        threads._memo.clear()
        self.clock = 1_000_000.0

    def tearDown(self):
        for p in self.patches:
            p.stop()
        threads._memo.clear()
        self.tmp.cleanup()

    def say(self, text, reply="ok", minutes=1.0):
        self.clock += minutes * 60
        with mock.patch.object(threads.time, "time", return_value=self.clock), \
                mock.patch.object(router.time, "time", return_value=self.clock):
            context = asyncio.run(threads.dialogue("kiosk", text, ""))
            threads.record("kiosk", text, reply)
        return context


class RouterTest(ThreadsCase):
    def test_a_named_project_opens_its_own_thread(self):
        thread, created = router.route(self.store, "o", "aggiungi il menu delle pizze bianche alla pizzeria", [PIZZA, ARMOR])
        self.assertTrue(created)
        self.assertEqual(thread.project, PIZZA.id)
        again, created = router.route(self.store, "o", "come va la pizzeria di Napoli?", [PIZZA, ARMOR])
        self.assertFalse(created)
        self.assertEqual(again.id, thread.id)

    def test_generic_words_do_not_name_a_project(self):
        thread, _ = router.route(self.store, "o", "crea un nuovo progetto per il sito della palestra", [PIZZA, ARMOR])
        self.assertEqual(thread.project, "")

    def test_follow_ups_stay_in_the_thread_and_new_topics_open_one(self):
        self.say("parliamo delle vacanze in Sardegna ad agosto")
        first = self.store.latest("device:kiosk").id
        self.say("e per il traghetto?")
        self.assertEqual(self.store.latest("device:kiosk").id, first)
        self.say("cambiamo argomento: quanto costa una bicicletta elettrica")
        self.assertNotEqual(self.store.latest("device:kiosk").id, first)
        self.assertEqual(len(self.store.all("device:kiosk")), 2)


    def test_a_short_unrelated_question_right_after_opens_a_new_thread(self):
        self.say("parliamo delle vacanze in Sardegna ad agosto")
        first = self.store.latest("device:kiosk").id
        self.say("come si prepara la carbonara?")
        self.assertNotEqual(self.store.latest("device:kiosk").id, first)
        self.say("perché?")
        self.assertEqual(len(self.store.all("device:kiosk")), 2)


class ContextTest(ThreadsCase):
    def test_a_project_is_resumed_with_its_own_exchanges_after_other_topics(self):
        self.say("per la pizzeria voglio i colori rosso e verde nel sito", "Rosso e verde, annotato.")
        self.say("ricetta della carbonara con guanciale e pecorino", "Ecco la ricetta.", minutes=30)
        self.say("che tempo farà domani a Milano secondo le previsioni", "Sole.", minutes=40)
        context = self.say("riprendiamo la pizzeria: che colori avevamo scelto?", minutes=600)
        self.assertIn("Sito Web Pizzeria Napoli", context)
        self.assertIn("Rosso e verde", context)
        self.assertNotIn("carbonara", context)
        self.assertNotIn("Milano", context)
        self.assertIn("40%", context)

    def test_the_newest_exchanges_survive_the_length_limit(self):
        for i in range(8):
            self.say(f"pizzeria dettaglio numero {i} " + "x" * 390, f"risposta {i} " + "y" * 590)
        context = self.say("pizzeria ultimo punto")
        self.assertLessEqual(len(context), threads.CONTEXT_CHARS)
        self.assertIn("risposta 7", context)

    def test_threads_survive_a_restart_and_can_be_forgotten(self):
        self.say("per la pizzeria voglio i colori rosso e verde nel sito", "Rosso e verde, annotato.")
        fresh = ThreadStore(Path(self.tmp.name))
        thread = fresh.latest("device:kiosk")
        self.assertEqual(thread.turns[-1].reply, "Rosso e verde, annotato.")
        with mock.patch.object(threads, "store", fresh):
            self.assertEqual(threads.forget_all(), 1)
        self.assertEqual(ThreadStore(Path(self.tmp.name)).all("device:kiosk"), {})


class ContinuesTest(ThreadsCase):
    def test_only_requests_carrying_on_a_thread_need_its_context(self):
        self.assertFalse(threads.continues("kiosk", "come si prepara la carbonara?"))
        self.say("per la pizzeria voglio i colori rosso e verde nel sito", "Rosso e verde, annotato.")
        self.assertTrue(threads.continues("kiosk", "e per il menu della pizzeria?"))
        self.assertTrue(threads.continues("kiosk", "cosa avevamo deciso?"))


class RecallTest(unittest.TestCase):
    def test_questions_about_the_conversation_are_recognised(self):
        self.assertTrue(threads.recalls("riprendiamo il sito della pizzeria: che colori avevamo deciso?"))
        self.assertTrue(threads.recalls("ti ricordi cosa ti ho detto ieri?"))
        self.assertTrue(threads.recalls("what had we decided about the menu?"))
        self.assertFalse(threads.recalls("che tempo fa domani a Milano?"))


class DiaryTest(ThreadsCase):
    def test_the_diary_is_written_at_background_priority(self):
        seen = []

        async def fake(prompt, **kwargs):
            seen.append(priority.scheduler.level())
            self.assertIn("carbonara", prompt)
            return {"title": "Cucina", "diary": "Ricetta della carbonara decisa: guanciale.", "open": ["comprare pecorino"]}

        for text in ("ricetta carbonara", "carbonara con guanciale", "carbonara quanto pecorino", "carbonara per quattro"):
            self.say(text)
        thread = self.store.latest("device:kiosk")
        with mock.patch("agenti.brain.llm.generate", fake), mock.patch.dict(priority.GRACE, {priority.BACKGROUND: 0.0}):
            asyncio.run(threads._summarize("device:kiosk", thread.id))
        self.assertEqual(seen, [priority.BACKGROUND])
        self.assertEqual(thread.diary, "Ricetta della carbonara decisa: guanciale.")
        self.assertEqual(thread.open, ["comprare pecorino"])
        self.assertEqual(thread.summarized, thread.total)
        self.assertIn("Ricetta della carbonara decisa", threads.describe(thread))


if __name__ == "__main__":
    unittest.main()
