import asyncio
import re
import unittest
from unittest import mock

from agenti.cloud import client
from agenti.cloud.catalog import BY_ID
from agenti.chat import intents
from agenti.chat.skills import people
from agenti.diorama import commands as diorama_commands
from agenti.particles.morphogenesis import synthesizer
from agenti.voices import synthesis


def thinking_reply(content: str, reasoning: str, finish: str) -> mock.Mock:
    response = mock.Mock(status_code=200, headers={})
    response.json.return_value = {"choices": [{"message": {"content": content, "reasoning": reasoning}, "finish_reason": finish}],
                                  "usage": {"completion_tokens": 9}}
    return response


class Vault:
    def get(self, pid):
        return {"key": "k", "options": {}}

    def configured(self, pid):
        return True


class ThinkingModelTest(unittest.TestCase):
    def setUp(self):
        client._thinkers.clear()

    def test_model_that_spends_its_budget_thinking_is_retried_without_thinking(self):
        posts = mock.AsyncMock(side_effect=[thinking_reply("", "Thinking Process", "length"), thinking_reply("Risposta", "", "stop")])
        with mock.patch.object(client, "vault", Vault()), mock.patch.object(client, "_post", posts):
            out = asyncio.run(client.complete("cloud:openai/gemma", [{"role": "user", "content": "x"}], max_tokens=300))
        self.assertEqual(out.text, "Risposta")
        first, second = (call.args[1] for call in posts.await_args_list)
        self.assertNotEqual(first.get("reasoning_effort"), "none")
        self.assertEqual(second["reasoning_effort"], "none")
        self.assertTrue(client.is_thinker("openai", "gemma"))

    def test_learned_thinker_is_asked_to_answer_directly_from_the_first_call(self):
        client.learn_thinker("openai", "gemma")
        body = client._openai_body(BY_ID["openai"], "gemma", [], "", 300, 0.1, {}, False)
        self.assertEqual(body["reasoning_effort"], "none")


class VisualConceptTest(unittest.TestCase):
    def test_a_word_inside_another_word_is_not_a_request_to_draw(self):
        self.assertIsNone(synthesizer.extract_visual_concept("Dimostrami che la radice di 2 è irrazionale"))

    def test_the_rest_of_a_sentence_is_not_a_thing_to_draw(self):
        self.assertIsNone(synthesizer.extract_visual_concept("Perché i dinosauri si sono estinti? Mi fai vedere come erano?"))

    def test_real_requests_still_work(self):
        self.assertEqual(synthesizer.extract_visual_concept("Mostrami un cuore umano"), "cuore umano")
        self.assertEqual(synthesizer.extract_visual_concept("Come è fatto un motore a reazione?"), "motore a reazione")


class SceneEditTest(unittest.TestCase):
    def test_short_orders_edit_the_open_scene(self):
        self.assertTrue(diorama_commands.is_scene_edit("aggiungi un albero a sinistra"))

    def test_requests_for_knowledge_or_documents_do_not(self):
        self.assertFalse(diorama_commands.is_scene_edit("Mi fai uno schema veloce sulla Rivoluzione francese?"))
        self.assertFalse(diorama_commands.is_scene_edit("Mi spieghi la differenza tra mitosi e meiosi e mi fai una tabella comparativa?"))


class PersonalStatementTest(unittest.TestCase):
    def test_a_statement_followed_by_a_question_about_something_else_is_a_conversation(self):
        self.assertTrue(intents.other_question("person_info", "Ciao! Sono Luca, ho 6 anni. Perché la luna ci segue?"))

    def test_a_question_about_the_person_stays_personal(self):
        self.assertFalse(intents.other_question("person_info", "Quanti anni ho?"))

    def test_other_intents_are_untouched(self):
        self.assertFalse(intents.other_question("weather", "Che tempo fa? E domani?"))

    def test_a_different_self_declared_name_blocks_profile_writes(self):
        self.assertEqual(people.other_speaker("Sono Luca, ho 6 anni", {"nunzio", "nunzio aprile", "aprile"}), "Luca")
        self.assertEqual(people.other_speaker("Sono Nunzio, ho 40 anni", {"nunzio", "nunzio aprile", "aprile"}), "")
        self.assertEqual(people.other_speaker("ho 36 anni", {"nunzio"}), "")
        self.assertTrue(people.WRITES.search("ho 36 anni"))


class VoiceHelpersTest(unittest.TestCase):
    def test_latin_text_can_use_a_stand_in_voice_other_scripts_cannot(self):
        self.assertTrue(synthesis._latin("Bom dia, como você está?"))
        self.assertFalse(synthesis._latin("مرحبا، كيف حالك اليوم؟"))
        self.assertFalse(synthesis._latin("Привет, это проверка."))

    def test_voice_language_decides_whether_audio_may_be_cached(self):
        self.assertTrue(synthesis._speaks("if_sara", "it"))
        self.assertFalse(synthesis._speaks("if_sara", "ar"))


class SpokenAnswerTest(unittest.TestCase):
    def test_markup_is_removed_from_spoken_answers(self):
        from agenti.agent.agent import plain
        raw = "somma $1, 3, \text{...}, 2n-1$ **Passo base**"
        text = plain(raw)
        self.assertNotRegex(text, r"[$*\\\t]")
        self.assertIn("1, 3, ..., 2n-1", text)
        self.assertTrue(re.search("Passo base", text))


if __name__ == "__main__":
    unittest.main()
