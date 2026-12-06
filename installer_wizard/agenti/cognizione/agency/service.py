import json
import logging
import re
from functools import lru_cache
from pathlib import Path

from state import store

from agenti.agency import cognition, critic, director, documents, workspace
from agenti.agency.client import AgencyRejected, AgencyUnavailable, client
from agenti.agency.memory import memory
from agenti.agency.text import clean, folder_name, unique_id
from agenti.agency.words import dictionary, lang_of, word
from agenti.brain.llm import BrainUnavailable
from agenti.brain.priority import ASSIST, scheduler

log = logging.getLogger("nuxiva.agency")
GOAL_MIN = 8
GOAL_MAX = 8000
DEFAULT_BUDGET = {"tokens": 4_000_000, "seconds": 7 * 24 * 3600, "parallel": 8}
CONTROLS = ("pause", "resume", "cancel")
TASK_ACTIONS = {"approve": "approve", "rework": "rework", "interrupt": "interrupt", "submit": "submit"}
AGENT_ID = re.compile(r"[a-z0-9_-]{1,64}")
MAX_ASSIGNEES = 32
TITLE_MAX = 200


class AgencyFailure(RuntimeError):
    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


async def start(goal: str, lang: str) -> dict:
    lang = lang_of(lang)
    goal = clean(goal, GOAL_MAX)
    if len(goal) < GOAL_MIN:
        raise AgencyFailure("goal")
    language_name = dictionary(lang)["language_name"]
    try:
        blueprint, planning_tokens = await director.think(goal, language_name)
        if not blueprint.tasks:
            raise AgencyFailure("empty_plan")
        reasoning, critic_tokens = await critic.interrogate(goal, blueprint, language_name)
    except BrainUnavailable as exc:
        raise AgencyFailure("brain") from exc
    known_decisions = [f"{d.topic}: {d.choice}" for d in blueprint.decisions]
    socratic = cognition.interrogate_goal(goal, known_decisions)
    specialists = cognition.recruit_specialists(goal, blueprint.architecture)
    project_id = unique_id(blueprint.title)
    folder = f"{folder_name(blueprint.title, project_id)} {project_id[-6:]}"
    try:
        await client.call("project_create", id=project_id, title=blueprint.title, goal=goal,
                          workspace=folder, budget=DEFAULT_BUDGET)
    except AgencyUnavailable as exc:
        raise AgencyFailure("unavailable") from exc
    context = {"goal": goal, "lang": lang, "language_name": language_name, "folder": folder,
               "work_dir": word(lang, "files", "work_dir"), "blueprint": blueprint.to_dict(),
               "reasoning": reasoning.to_dict(), "socratic": socratic, "specialists": specialists,
               "planning_tokens": planning_tokens + critic_tokens}
    memory.save(project_id, context)
    workspace.write(folder, word(lang, "files", "plan_file"), documents.plan(blueprint, goal, lang))
    workspace.write(folder, word(lang, "files", "reasoning_file"), documents.reasoning(reasoning, lang))
    detail = await client.call("project_plan", id=project_id, tasks=[t.spec() for t in blueprint.tasks],
                               decisions=[d.spec() for d in blueprint.decisions],
                               questions=[q.spec() for q in blueprint.questions])
    assigned = _team_assignees(blueprint, specialists, goal)
    if assigned:
        try:
            await client.call("project_assign", id=project_id, agents=assigned)
        except (AgencyUnavailable, AgencyRejected, AttributeError):
            pass
    store.event("INFO", f"Agency project {project_id} planned with {len(blueprint.tasks)} tasks and {len(assigned)} agents", "agency")
    return detail


ROLE_EXPERTS: dict[str, tuple[str, ...]] = {
    "frontend": ("web-developer", "ux-designer"),
    "ui": ("ux-designer", "graphic-designer"),
    "ux": ("ux-designer", "graphic-designer"),
    "design": ("graphic-designer", "ux-designer"),
    "backend": ("backend-developer", "python-developer", "database-engineer"),
    "api": ("backend-developer", "software-architect"),
    "database": ("database-engineer", "database-admin"),
    "testing": ("deploy-verifier", "code-reviewer"),
    "qa": ("deploy-verifier", "code-reviewer"),
    "security": ("cybersecurity", "code-reviewer"),
    "devops": ("devops-engineer", "server-linux-admin"),
    "architect": ("software-architect", "project-manager"),
    "software": ("software-engineer", "python-developer"),
    "hardware": ("electronics-engineer", "robotics-maker"),
    "electrical": ("electrician", "electronics-engineer"),
    "electronics": ("electronics-engineer", "electrician"),
    "firmware": ("embedded-firmware", "systems-programmer"),
    "control": ("robotics-maker", "embedded-firmware"),
    "mechanical": ("mechanic", "metalworker", "printing-3d"),
    "cad": ("printing-3d", "robotics-maker", "teacher-engineering"),
    "robotics": ("robotics-maker", "electronics-engineer", "embedded-firmware"),
    "ecommerce": ("ecommerce-seo", "web-developer", "backend-developer"),
    "seo": ("ecommerce-seo", "marketing"),
    "ai": ("ai-engineer", "python-developer"),
}


@lru_cache(maxsize=1)
def _expert_catalog() -> tuple[tuple[str, tuple[str, ...]], ...]:
    path = Path(__file__).resolve().parents[1] / "experts" / "catalog.json"
    if not path.is_file():
        return ()
    try:
        items = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return ()
    entries: list[tuple[str, tuple[str, ...]]] = []
    for item in items if isinstance(items, list) else []:
        if not isinstance(item, dict):
            continue
        eid = str(item.get("id") or "").strip().lower()
        if not eid:
            continue
        kws = tuple(str(k).strip().lower() for k in (item.get("keywords") or []) if isinstance(k, str) and len(k.strip()) >= 4)
        entries.append((eid, kws))
    return tuple(entries)


def _fleet_id(expert_id: str) -> str:
    return f"esperto-{expert_id}"[:64].rstrip("-")


def _team_assignees(blueprint, specialists, goal: str = "") -> list[str]:
    catalog = _expert_catalog()
    known = {eid for eid, _ in catalog}
    names: list[str] = []

    def add(agent_id: str) -> None:
        if agent_id and AGENT_ID.fullmatch(agent_id) and agent_id not in names:
            names.append(agent_id)

    for role in getattr(blueprint, "roles", ()) or ():
        rid = str(getattr(role, "id", "") or "").strip().lower()
        mission = str(getattr(role, "mission", "") or "").lower()
        matched_role = False
        for key, experts in ROLE_EXPERTS.items():
            if key in rid or re.search(rf"\b{re.escape(key)}\w*", mission):
                for eid in experts:
                    if not known or eid in known:
                        add(_fleet_id(eid))
                        matched_role = True
        if not matched_role and rid and rid in known:
            add(_fleet_id(rid))

    corpus = f"{goal} {getattr(blueprint, 'title', '')} {getattr(blueprint, 'summary', '')} {getattr(blueprint, 'architecture', '')}".lower()
    scored: list[tuple[int, str]] = []
    for eid, kws in catalog:
        hits = sum(1 for kw in kws if re.search(rf"\b{re.escape(kw)}", corpus))
        if hits:
            scored.append((hits, eid))
    scored.sort(key=lambda pair: (-pair[0], pair[1]))
    for _, eid in scored[:6]:
        add(_fleet_id(eid))

    if len(getattr(blueprint, "tasks", ()) or ()) >= 4 and (not known or "project-manager" in known):
        add(_fleet_id("project-manager"))
    if len(getattr(blueprint, "tasks", ()) or ()) >= 6 and (not known or "software-architect" in known):
        add(_fleet_id("software-architect"))

    items = specialists.get("specialists") if isinstance(specialists, dict) else (specialists if isinstance(specialists, list) else [])
    for item in items or []:
        sid = str(item.get("id") or item.get("role") or "" if isinstance(item, dict) else item).strip().lower()
        if sid in known:
            add(_fleet_id(sid))
        elif sid and not names:
            add(sid)
    return names[:MAX_ASSIGNEES]


async def launch(goal: str, lang: str) -> None:
    try:
        with scheduler.background(ASSIST):
            await start(goal, lang)
    except AgencyFailure as exc:
        store.event("WARN", f"Agency project not started: {exc.code}", "agency")
    except (AgencyRejected, AgencyUnavailable, workspace.WorkspaceError, OSError) as exc:
        log.error("Agency project start failed: %s", type(exc).__name__)
        store.event("ERROR", f"Agency project start failed: {type(exc).__name__}", "agency")


async def overview() -> dict:
    capacity = await client.call("capacity")
    projects = await client.call("project_list")
    return {"capacity": capacity, "projects": projects}


async def detail(project_id: str) -> dict:
    data = await client.call("project_get", id=project_id)
    try:
        context = memory.load(project_id)
    except KeyError:
        context = {}
    data["blueprint"] = context.get("blueprint")
    data["reasoning"] = context.get("reasoning")
    data["folder"] = context.get("folder")
    return data


async def control(project_id: str, action: str) -> dict:
    if action not in CONTROLS:
        raise AgencyFailure("invalid")
    result = await client.call("project_control", id=project_id, action=action)
    if action in ("pause", "cancel"):
        from agenti.agency.runner import runner
        await runner.release_project(project_id)
    return result


async def answer(project_id: str, question: str, option: str | None = None, answer_text: str | None = None) -> dict:
    return await client.call("project_answer", id=project_id, question=question, option=option, answer=answer_text)



async def rename(project_id: str, title: str) -> dict:
    title = clean(title, TITLE_MAX)
    if not title:
        raise AgencyFailure("invalid")
    return await client.call("project_rename", id=project_id, title=title)


async def archive(project_id: str, archived: bool) -> dict:
    return await client.call("project_archive", id=project_id, archived=bool(archived))


async def assign(project_id: str, agents: list) -> dict:
    if not isinstance(agents, list) or len(agents) > MAX_ASSIGNEES:
        raise AgencyFailure("invalid")
    clean_agents = []
    for agent in agents:
        if not isinstance(agent, str) or not AGENT_ID.fullmatch(agent):
            raise AgencyFailure("invalid")
        if agent not in clean_agents:
            clean_agents.append(agent)
    return await client.call("project_assign", id=project_id, agents=clean_agents)


async def delete(project_id: str, confirm: str) -> dict:
    if confirm != project_id:
        raise AgencyFailure("confirm")
    result = await client.call("project_delete", id=project_id, confirm=confirm)
    memory.forget(project_id)
    return result


async def force_delete(project_id: str) -> dict:
    try:
        current = await client.call("project_get", id=project_id)
        status = str((current.get("project") or {}).get("status") or "")
        if status in ("running", "planning", "waiting_user"):
            await control(project_id, "pause")
    except (AgencyUnavailable, AgencyRejected):
        pass
    from agenti.agency.runner import runner
    await runner.release_project(project_id)
    return await delete(project_id, project_id)


async def review(project_id: str, task_id: str, action: str, feedback: str = "") -> dict:
    if action not in TASK_ACTIONS:
        raise AgencyFailure("invalid")
    fields = {"project": project_id, "task": task_id, "action": TASK_ACTIONS[action]}
    text = clean(feedback, 600)
    if text and action == "rework":
        fields["feedback"] = text
    return await client.call("task_update", **fields)
