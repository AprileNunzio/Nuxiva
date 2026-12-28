import asyncio
import importlib.util
import re
import unittest

from agenti.agent import registry
from agenti.agent.toolbox import Toolbox

SYMPY = importlib.util.find_spec("sympy") is not None


class CalculateToolTests(unittest.TestCase):

    def setUp(self):
        from agenti.agent import tools_math
        self.tools_math = tools_math

    @unittest.skipUnless(SYMPY, "sympy non installato")
    def test_quadratic_equation_is_solved_exactly(self):
        out = asyncio.run(self.tools_math.calculate("2x^2-5x+3=0"))
        self.assertIn("discriminante=1", out)
        self.assertIn("{1, 3/2}", out)

    @unittest.skipUnless(SYMPY, "sympy non installato")
    def test_plain_arithmetic_and_division_by_zero(self):
        self.assertEqual(asyncio.run(self.tools_math.calculate("17*23")), "391")
        self.assertTrue(asyncio.run(self.tools_math.calculate("1/0")).startswith("ERRORE"))

    def test_code_injection_is_refused(self):
        for text in ("__import__('os').system('id')", "open('/etc/passwd')", "x" * 500):
            self.assertTrue(asyncio.run(self.tools_math.calculate(text)).startswith("ERRORE"))


class SkillCoverageTests(unittest.TestCase):

    def test_arithmetic_pattern_does_not_claim_an_equation(self):
        from agenti.skills import library
        pattern = re.compile(r"(?i)(?:quanto\s+fa|calcola)?\s*-?\d+\s*(?:pi[uù]|meno|per|[+\-*/x])\s*-?\d+")
        self.assertFalse(library._covers(pattern, "risolvi l'equazione 2x^2-5x+3=0"))
        self.assertTrue(library._covers(pattern, "quanto fa 17 per 23?"))


class AgentAsToolTests(unittest.TestCase):

    def test_calling_an_agent_loads_its_tools(self):
        rows = [dict(registry.TOOLS[n]) for n in ("set_timer", "cancel_timer", "list_timers") if n in registry.TOOLS]
        if not rows:
            self.skipTest("strumenti dei timer non registrati")
        box = Toolbox("sveglia", rows)
        owner = box.owners[rows[0]["name"]]
        step = box.open_agent(owner, [])
        self.assertIsNotNone(step)
        self.assertTrue(step["result"].startswith("SCHEMA CARICATO"))
        self.assertTrue(step["loaded"])


if __name__ == "__main__":
    unittest.main()
