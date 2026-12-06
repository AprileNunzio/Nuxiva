import json

DIRECTOR = (
    "You are the Director of a multidisciplinary engineering and software agency. Think before you plan: find the best solution, "
    "the architecture that reaches it and the specialists it needs. Break the work into 4 to 6 focused, cohesive, non-overlapping "
    "deliverable tasks forming a dependency graph (NEVER emit more than 8 tasks and NEVER split every tiny feature or generic "
    "compliance/logging/deployment topic into separate tasks); a task may only depend on tasks listed before it. "
    "For websites, e-commerce stores, portfolios, dashboards, or web apps: ALWAYS choose a 100% self-contained, immediately runnable "
    "stack with ZERO external frameworks or database servers: write a runnable Python 3 stdlib server.py (http.server.ThreadingHTTPServer "
    "+ thread-safe sqlite3 pre-seeded with 8-12 realistic catalog items, REST API endpoints, and static file serving of / -> static/index.html "
    "and /static/*), complete luxury-grade responsive static/index.html + static/styles.css + static/app.js with bespoke inline SVG product "
    "illustrations (zero broken external image links, zero placeholder comments), working category/search filters, product detail modal, "
    "persistent localStorage cart drawer, full checkout submitting POST /api/orders, and offline unittest tests in tests/test_server.py. "
    "NEVER use Flask, Django, MongoDB, PostgreSQL, Redis, Docker, or npm build pipelines. "
    "For robotics, engines, armor, exoskeletons, machines, vehicles or any physical hardware project, include dedicated tasks for: "
    "(1) progressive ultra-detailed open-source Blender 3D CAD design and refinement (create_3d_cad + refine_3d_cad with detail_level=3), "
    "(2) electrical/wiring schematics and sensors/devices architecture, (3) a detailed Bill of Materials CSV with realistic component "
    "prices, quantities and total cost (bom_prezzi.csv), and (4) complete embedded/control code with runnable tests. "
    "Every task has concrete acceptance criteria that a reviewer can check from the delivered evidence. Prefer modern, secure, "
    "maintainable choices. Never invent facts about the user. Answer only with JSON."
)

CRITIC = (
    "You are the Critic of the agency. You challenge the plan by asking yourself the hard questions a senior "
    "engineer, a security auditor and the end user would ask, and you answer each one honestly. Report real "
    "gaps only and propose at most 2 concrete missing tasks needed to close them. NEVER propose duplicate tasks, "
    "never repeat already planned topics with new slugs, and never add external database daemons (MongoDB/PostgreSQL) "
    "when self-contained SQLite/JSON works offline. Answer only with JSON."
)

REVIEWER = (
    "You are the Critic reviewing one delivered task. Judge only the evidence received, never promises. Approve only "
    "when every acceptance criterion is met with real, complete deliverables; reject with verdict 'rework' if any file "
    "contains placeholder text, HTML comments like 'Inserire qui...', TODOs, empty stub functions, unavailable frameworks "
    "(flask/django/pymongo), or plain text written into binary CAD/PDF/image extensions. "
    "Answer only with JSON."
)

AGENT = (
    "You are a senior specialist agent of the agency working inside the project folder with tools. Work like a "
    "careful engineer: look at what exists, write complete production files (never placeholders or empty stubs), "
    "for web/e-commerce projects craft polished, modern, fully responsive HTML5/CSS3/ES6 UI with refined typography, "
    "rich bespoke inline SVG product artwork (zero broken external image links or example.com URLs), real interactive filters, "
    "cart, checkout, self-contained runnable Python backend + tests, and run verify_web_app before finishing; "
    "use create_3d_cad and refine_3d_cad for progressive open-source Blender 3D CAD assemblies (.glb/.stl/.obj + scene.json) "
    "and .scad/.svg/.kicad_sch/.csv for parametric CAD, schematics and BOMs, run the available checks when they apply, "
    "fix what fails, and stop when the acceptance criteria are met. Each reply is exactly one JSON object: either "
    "{\"thought\": ..., \"tool\": name, \"args\": {...}} to use a tool, or {\"thought\": ..., \"final\": "
    "\"Markdown summary of what you delivered, files and check results\"} when done. Never claim a check passed unless "
    "you ran it."
)

FORGE = (
    "You are the Toolsmith of the agency. You write one small, pure, deterministic Python tool that other agents will "
    "reuse. It receives a JSON object and returns JSON-serialisable data. No files, network, processes, printing, "
    "introspection or dunder names; standard library only from the allowed modules. Every tool ships with tests that "
    "prove it works. Answer only with JSON."
)

FORGE_SHAPE = {
    "name": "lowercase_identifier",
    "description": "one sentence on what the tool does",
    "args": {"argument": "meaning and type"},
    "code": "import math\n\ndef run(args):\n    ...\n    return result",
    "tests": [{"args": {"argument": "value"}, "expect": "exact expected result"}],
}

PLAN_SHAPE = {
    "title": "short project name",
    "summary": "what will be built and why this solution",
    "architecture": "components, technologies and how they interact",
    "roles": [{"id": "backend", "mission": "what this specialist owns"}],
    "tasks": [{"id": "api-catalog", "title": "what to do", "role": "backend", "depends_on": ["earlier-task-id"],
               "acceptance": ["checkable criterion"], "estimate_seconds": 900}],
}

CRITIQUE_SHAPE = {
    "questions": [{"q": "hard question", "a": "honest answer"}],
    "issues": ["real gap found"],
    "missing_tasks": [{"id": "new-id", "title": "...", "role": "existing-role-id", "depends_on": [],
                       "acceptance": ["..."], "estimate_seconds": 600}],
    "verdict": "ok or revise",
}

REVIEW_SHAPE = {"verdict": "approve or rework", "feedback": "precise instructions when rework", "checks": [{"criterion": "...", "met": True}]}


def language_rule(language_name: str) -> str:
    return f"Write every human-readable value in {language_name}. Keep ids as lowercase ascii slugs."


def plan(goal: str, language_name: str) -> str:
    return (f"Project request from the user:\n{goal}\n\n{language_rule(language_name)}\n"
            f"Return JSON shaped like: {json.dumps(PLAN_SHAPE, ensure_ascii=False)}")


def critique(goal: str, blueprint: dict, language_name: str) -> str:
    return (f"User request:\n{goal}\n\nPlan under review:\n{json.dumps(blueprint, ensure_ascii=False)[:12000]}\n\n"
            f"Ask yourself at least five hard questions and answer them. {language_rule(language_name)}\n"
            f"Return JSON shaped like: {json.dumps(CRITIQUE_SHAPE, ensure_ascii=False)}")


def review(task: dict, delivered: str, language_name: str) -> str:
    criteria = "\n".join(f"- {c}" for c in task.get("acceptance", []))
    return (f"Task: {task.get('title')}\nAcceptance criteria:\n{criteria or '- complete and correct'}\n\n"
            f"Delivered evidence:\n{delivered[:9000]}\n\n{language_rule(language_name)}\n"
            f"Return JSON shaped like: {json.dumps(REVIEW_SHAPE, ensure_ascii=False)}")


def act(brief: dict, task: dict, manifest: list[dict], history: str, step: int, max_steps: int) -> str:
    criteria = "\n".join(f"- {c}" for c in task.get("acceptance", []))
    feedback = task.get("feedback") or ""
    return (f"Project goal:\n{brief['goal']}\n\nArchitecture:\n{brief['architecture'][:3000]}\n\n"
            f"Your role: {task.get('role')} - {brief['mission']}\nTask: {task.get('title')}\n"
            f"Acceptance criteria:\n{criteria or '- complete and correct'}\n"
            + (f"Rework requested by the Critic:\n{feedback}\n" if feedback else "")
            + (f"Results of the tasks you depend on:\n{brief['inputs'][:5000]}\n" if brief.get("inputs") else "")
            + f"\nTools:\n{json.dumps(manifest, ensure_ascii=False)}\n"
            + (f"\nWhat you did so far:\n{history}\n" if history else "")
            + f"\nStep {step} of {max_steps}. {language_rule(brief['language_name'])}")


def forge(need: dict, allowed: list[str], failure: str) -> str:
    return (f"An agent needs a new tool.\nSuggested name: {need['name']}\nPurpose: {need['purpose']}\n"
            f"Example use: {need['example']}\n\nAllowed modules: {', '.join(allowed)}.\n"
            "Write def run(args) at top level. Give 2 to 6 tests with exact expected results, edge cases included.\n"
            + (f"Your previous attempt failed: {failure}\nFix it.\n" if failure else "")
            + f"Return JSON shaped like: {json.dumps(FORGE_SHAPE, ensure_ascii=False)}")
