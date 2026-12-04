from agenti.riunione import minutes, session, speakers, team

CHAIR = "ceo"
MAX_ROUNDS = 8
BUDGET_COMPONENT = "riunione"


async def _think(prompt: str) -> dict:
    from agenti.brain.llm import generate
    reply = await generate(prompt, as_json=True, max_tokens=900, kind="deep", component=BUDGET_COMPONENT)
    if not isinstance(reply, dict):
        raise ValueError("meeting_bad_reply")
    return reply


async def _calc(who: str, name: str, args: dict) -> str:
    from agenti.authz import gate
    from agenti.team import runner
    gate.require_tool(name, args)
    return await runner.execute(name, args, f"riunione:{who}")


def _tools_of(who: str) -> set[str]:
    from agenti._registry import registry
    found = registry.get(who)
    return set(found.manifest.get("tools", [])) if found else set()


def _notify(who: str, line: str) -> None:
    from agenti.team.board import board
    board.post(f"riunione:{who}", "tutti", line, "riunione")


async def convene(meeting_id: str, topic: str, experts: dict[str, str], rounds: int, *, lang: str = "it", why: str = "") -> dict:
    rounds = max(1, min(rounds, MAX_ROUNDS))
    speak = speakers.build(experts, CHAIR, _think, _calc, _tools_of, lang)
    report = await session.run(meeting_id, topic, CHAIR, experts, speak, rounds_max=rounds, notify=_notify)
    report = {**report, "team": {"experts": experts, "why": why}}
    minutes.save(meeting_id, report)
    return report


async def hold(meeting_id: str, topic: str, rounds: int, *, lang: str = "it") -> dict:
    from agenti._registry import registry
    chosen = await team.propose(topic, registry.agents(), _think, lang)
    return await convene(meeting_id, topic, chosen["experts"], rounds, lang=lang, why=chosen["why"])
