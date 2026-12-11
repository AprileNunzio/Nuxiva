import asyncio
import unittest
from unittest import mock

from agenti.agent import agent as agent_module
from agenti.agent import guard, lexicon, registry
from agenti.agent.agent import Agent
from agenti.agent.toolbox import MAX_LOADED, MAX_SEARCHES, SEARCH, Toolbox
from agenti.chat import context

LOADED = "Strumenti caricati, gli UNICI che puoi chiamare:\n"
INDEX = "Indice degli strumenti"


def _rows(*names: str) -> list[dict]:
    return [registry.TOOLS[n] for n in names if n in registry.TOOLS]


def _loaded(system: str) -> str:
    return system.split(LOADED, 1)[1].split("\n\n", 1)[0]


class Simulator:
    def __init__(self, plan: list[tuple[str, dict]]) -> None:
        self.plan = list(plan)
        self.systems: list[str] = []
        self.prompts: list[str] = []

    async def __call__(self, prompt: str, system: str = "", **_kwargs) -> dict:
        self.systems.append(system)
        self.prompts.append(prompt)
        if not self.plan:
            return {"answer": "Fatto, signore."}
        name, args = self.plan[0]
        if name != SEARCH and f"- {name}(" not in _loaded(system):
            return {"tool": SEARCH, "args": {"query": f"select:{name}"}}
        self.plan.pop(0)
        return {"tool": name, "args": args}


class Blind(Simulator):
    async def __call__(self, prompt: str, system: str = "", **_kwargs) -> dict:
        self.systems.append(system)
        if not self.plan:
            return {"answer": "Fatto, signore."}
        name, args = self.plan.pop(0)
        return {"tool": name, "args": args}


class ToolLoadingTests(unittest.TestCase):
    def setUp(self):
        registry.refresh()
        context.device.set("kiosk")
        context.voice.set("nunzio")
        self.agent = Agent()
        self.rows = _rows("now", "list_timers", "music_now", "web_research")
        self.ran: list[str] = []

    async def _run_as(self, name, args):
        self.ran.append(name)
        return "" if name == "music_now" else f"ok {name}"

    def _go(self, brain, request="che ore sono?", rows=None):
        box = Toolbox("", rows if rows is not None else self.rows)
        with mock.patch.object(self.agent, "toolbox", return_value=box), \
                mock.patch.object(agent_module, "generate", brain), \
                mock.patch.object(agent_module.runner, "run_as", self._run_as), \
                mock.patch.object(agent_module, "_conversation", return_value=""):
            return asyncio.run(self.agent.run(request))

    def test_first_turn_sends_only_the_index_and_core_schemas(self):
        brain = Simulator([])
        self._go(brain)
        system = brain.systems[0]
        self.assertIn(INDEX, system)
        self.assertIn("now", system.split(INDEX, 1)[1].split(LOADED, 1)[0])
        self.assertNotIn("- now(", _loaded(system))
        self.assertIn("- web_research(", _loaded(system))

    def test_question_and_answer_loads_the_schema_then_runs_the_tool(self):
        brain = Simulator([("now", {})])
        reply = self._go(brain)
        self.assertEqual(reply, "Fatto, signore.")
        self.assertEqual(self.ran, ["now"])
        self.assertIn(f'{SEARCH}({{"query": "select:now"}})', brain.prompts[1])
        self.assertNotIn("- now(", _loaded(brain.systems[0]))
        self.assertIn("- now(", _loaded(brain.systems[1]))

    def test_unloaded_tool_is_never_executed_on_first_call(self):
        brain = Blind([("list_timers", {}), ("list_timers", {})])
        self._go(brain)
        self.assertEqual(self.ran, ["list_timers"])
        self.assertIn("- list_timers(", _loaded(brain.systems[1]))
        self.assertNotIn("- list_timers(", _loaded(brain.systems[0]))

    def test_tools_outside_the_role_cannot_be_loaded_or_run(self):
        hidden = next(n for n in registry.TOOLS if n not in {r["name"] for r in self.rows})
        brain = Blind([(SEARCH, {"query": f"select:{hidden}"}), (hidden, {})])
        self._go(brain)
        self.assertEqual(self.ran, [])
        self.assertNotIn(f"- {hidden}(", _loaded(brain.systems[-1]))
        self.assertIn("inesistenti o non consentiti", self.agent.last_steps[0]["result"])
        self.assertIn("inesistente o non consentito", self.agent.last_steps[1]["result"])

    def test_search_budget_and_stall_stop_the_loop(self):
        brain = Blind([(SEARCH, {"query": f"zzz{i}"}) for i in range(8)])
        reply = self._go(brain)
        searches = [s for s in self.agent.last_steps if s["tool"] == SEARCH]
        self.assertLessEqual(len(searches), guard.STALL)
        self.assertIn("Mi fermo qui", reply)
        self.assertEqual(self.ran, [])

    def test_search_limit_is_enforced(self):
        steps = [{"tool": SEARCH, "args": {"query": f"q{i}"}, "result": "x", "loaded": []} for i in range(MAX_SEARCHES)]
        step = Toolbox("", self.rows).search("altro", steps)
        self.assertTrue(step["result"].startswith("ERRORE"))
        self.assertEqual(step["loaded"], [])

    def test_loaded_tools_are_capped(self):
        rows = [r for r in registry.TOOLS.values()][: MAX_LOADED * 2]
        box = Toolbox("", rows)
        steps = [{"tool": SEARCH, "args": {}, "result": "", "loaded": [r["name"] for r in rows]}]
        self.assertLessEqual(len(box.loaded(steps)), MAX_LOADED)

    def test_repeated_successful_call_is_refused(self):
        brain = Simulator([("now", {}), ("now", {})])
        self._go(brain)
        self.assertEqual(self.ran, ["now"])
        self.assertTrue(any("già stato eseguito" in s["result"] for s in self.agent.last_steps))

    def test_empty_result_is_flagged_for_verification(self):
        brain = Simulator([("music_now", {})])
        self._go(brain)
        self.assertEqual(self.agent.last_steps[-1]["result"], guard.EMPTY)

    def test_prompt_stays_small_with_every_tool_available(self):
        rows = [t for t in registry.available("completo")]
        brain = Simulator([])
        self._go(brain, rows=rows)
        full = Toolbox("", rows).schemas([r["name"] for r in rows])
        self.assertLess(len(_loaded(brain.systems[0])) * 5, len(full))


class LexiconTests(unittest.TestCase):
    ENTRIES = [("weather_forecast", "previsioni meteo pioggia temperatura vento"),
               ("send_email", "invia una email con allegati a un contatto"),
               ("create_site", "crea un sito web statico")]

    def test_python_ranking_handles_italian_inflections(self):
        self.assertEqual(lexicon._python_rank("previsione della pioggia", self.ENTRIES, 3)[0][0], "weather_forecast")
        self.assertEqual(lexicon._python_rank("creazione siti", self.ENTRIES, 3)[0][0], "create_site")
        self.assertEqual(lexicon._python_rank("zzz", self.ENTRIES, 3), [])

    def test_native_and_python_agree(self):
        native = lexicon.native_core.symbol("tools_rank")
        if native is None:
            self.skipTest("modulo nativo assente")
        for query in ("meteo pioggia", "email contatto", "sito web", "send_email"):
            self.assertEqual([n for n, _ in native(query, self.ENTRIES, 3)],
                             [n for n, _ in lexicon._python_rank(query, self.ENTRIES, 3)])


if __name__ == "__main__":
    unittest.main()
