import unittest

from agenti.whiteboard import service
from agenti.locale import prompts
from agenti.vision import describe, sight


class PromptTests(unittest.TestCase):

    def test_directive_names_the_output_language_in_any_script(self):
        for lang, name in (("ja", "日本語"), ("ar", "العربية"), ("ru", "русский"), ("hi", "हिन्दी"), ("fr-CA", "français")):
            self.assertIn(name, prompts.directive(lang))
        self.assertIn("italiano", prompts.directive(None))

    def test_internal_prompts_carry_no_fixed_output_language(self):
        for text in (service.EXPLAIN_SYSTEM, describe.PROMPT, sight.READ_PROMPT, sight.HELD_PROMPT):
            self.assertNotIn("italiano", text.lower())
            self.assertNotIn("Rispondi", text)

    def test_compose_appends_the_directive(self):
        self.assertTrue(prompts.compose("Do it.", "es").endswith("español."))


if __name__ == "__main__":
    unittest.main()
