import json

from agenti.riunione import audit, factory, minutes, project, session, speakers, team

CHAIR = "ceo"
MAX_ROUNDS = 8
BUDGET_COMPONENT = "meeting"
SHARED_TOOLS = frozenset({"part_sourcing"})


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


def _specs(who: str) -> dict[str, dict]:
    from agenti.agent import registry
    registry.available("completo")
    return {name: spec for name, spec in registry.TOOLS.items()
            if (spec.get("agent") == who or name in SHARED_TOOLS) and tuple(spec.get("effects", ())) == ("read",)}


def _tools_of(who: str) -> set[str]:
    return set(_specs(who))


def _tool_help(who: str, name: str) -> str:
    spec = _specs(who).get(name)
    if spec is None:
        return ""
    return f"{name}: {spec['description']} Argomenti: {json.dumps(spec['args'], ensure_ascii=False)}"


def _notify(who: str, line: str) -> None:
    from agenti.team.board import board
    board.post(f"riunione:{who}", "tutti", line, "riunione")


async def convene(meeting_id: str, topic: str, experts: dict[str, str], rounds: int, *, lang: str = "it", why: str = "", missing: list | None = None) -> dict:
    rounds = max(1, min(rounds, MAX_ROUNDS))
    speak = speakers.build(experts, CHAIR, _think, _calc, _tools_of, lang, _tool_help)
    report = await session.run(meeting_id, topic, CHAIR, experts, speak, rounds_max=rounds, notify=_notify)
    report = {**report, "team": {"experts": experts, "why": why, "missing": missing or []}}
    minutes.save(meeting_id, report)
    return report


async def hold(meeting_id: str, topic: str, rounds: int, *, lang: str = "it") -> dict:
    from agenti._registry import registry
    chosen = await team.propose(topic, registry.agents(), _think, lang)
    return await convene(meeting_id, topic, chosen["experts"], rounds, lang=lang, why=chosen["why"], missing=chosen["missing"])


async def _proposals(missing: list[dict], lang: str) -> list[dict]:
    from agenti import _genesis, _layout
    return await factory.proposals(missing, _think, lambda spec: _genesis.decide(spec), list(_layout.categories()), lang)


async def build_project(project_id: str, topic: str, rounds: int, *, lang: str = "it") -> dict:
    layout = await project.plan(topic, _think, lang)
    parts = []
    for index, part in enumerate(layout["parts"], start=1):
        report = await hold(f"{project_id}-{index}", project.topic_for(topic, part, layout["interfaces"]), rounds, lang=lang)
        parts.append({**part, "meeting": f"{project_id}-{index}", "report": report})
    result = {"project": topic, "layout": layout, "parts": parts, "summary": project.summary(parts),
              "audit": await audit.run(parts, layout["interfaces"], _think, lang)}
    result["proposals"] = await _proposals(result["summary"]["missing_disciplines"], lang)
    minutes.save(project_id, result)
    return result
