import sys
import unittest
from pathlib import Path
from unittest.mock import AsyncMock, patch

ROOT = Path(__file__).resolve().parents[1]
for extra in (ROOT, ROOT / "backend", ROOT / "agenti"):
    if str(extra) not in sys.path:
        sys.path.insert(0, str(extra))

from agenti.agency import blueprint, prompts, runner, service, tools


class BlueprintDeduplicationTests(unittest.TestCase):
    def test_extend_rejects_duplicate_titles_and_base_slugs_and_caps_additions(self):
        bp = blueprint.parse({
            "title": "Aurelia Gioielli",
            "summary": "E-commerce di lusso",
            "architecture": "Python + SQLite + HTML5/CSS3/ES6",
            "roles": [{"id": "backend", "mission": "API"}, {"id": "frontend", "mission": "UI"}],
            "tasks": [
                {"id": "api-products", "title": "API catalogo prodotti", "role": "backend"},
                {"id": "implement-security-measures", "title": "Misure di sicurezza dati", "role": "backend"},
            ],
        }, "Crea e-commerce gioielli")
        added = blueprint.extend(bp, [
            {"id": "implement-security-measures-18", "title": "Misure di sicurezza dati!", "role": "backend"},
            {"id": "scale-system", "title": "API catalogo prodotti", "role": "backend"},
            {"id": "checkout-ui", "title": "Carrello e checkout", "role": "frontend"},
            {"id": "checkout-ui-2", "title": "Carrello e checkout", "role": "frontend"},
            {"id": "order-tests", "title": "Test automatici ordini", "role": "backend"},
            {"id": "extra-1", "title": "SEO e metadati", "role": "frontend"},
            {"id": "extra-2", "title": "Task oltre il limite", "role": "frontend"},
        ])
        self.assertEqual([t.id for t in added], ["checkout-ui", "order-tests", "extra-1"])
        self.assertEqual(len(bp.tasks), 5)

    def test_web_prompts_require_self_contained_runnable_stack(self):
        self.assertIn("NEVER use Flask, Django, MongoDB, PostgreSQL", prompts.DIRECTOR)
        self.assertIn("inline SVG", prompts.DIRECTOR)
        self.assertIn("at most 2", prompts.CRITIC)
        self.assertIn("inline SVG", prompts.AGENT)

    def test_validate_artifact_rejects_html_placeholders_and_flask(self):
        err_html = tools._validate_artifact(
            "static/index.html",
            "<html><body>" + "x" * 200 + "<!-- Inserire qui le card dei prodotti --></body></html>",
        )
        self.assertIsNotNone(err_html)
        err_flask = tools._validate_artifact("app.py", "from flask import Flask\napp = Flask(__name__)\n" + "# ok\n" * 40)
        self.assertIsNotNone(err_flask)
        ok_stdlib = tools._validate_artifact("server.py", "from http.server import ThreadingHTTPServer\nimport sqlite3\n" + "# real\n" * 40)
        self.assertIsNone(ok_stdlib)


class RunnerReleasePausedProjectTests(unittest.IsolatedAsyncioTestCase):
    async def test_pause_releases_stale_running_tasks_so_new_projects_never_starve(self):
        r = runner.Runner()
        calls = []

        async def fake_call(method, **kwargs):
            calls.append((method, kwargs))
            if method == "project_control":
                return {"ok": True}
            if method == "project_get":
                return {
                    "project": {"id": "p-old", "status": "paused"},
                    "tasks": [
                        {"id": "t1", "status": "running"},
                        {"id": "t2", "status": "pending"},
                        {"id": "t3", "status": "running"},
                    ],
                }
            return {"ok": True}

        with patch.object(service.client, "call", side_effect=fake_call), \
                patch.object(runner.client, "call", side_effect=fake_call), \
                patch("agenti.agency.runner.runner", r):
            await service.control("p-old", "pause")

        interrupted = [kw["task"] for m, kw in calls if m == "task_update" and kw.get("action") == "interrupt"]
        self.assertEqual(interrupted, ["t1", "t3"])

    async def test_reconcile_interrupts_running_tasks_inside_paused_project(self):
        r = runner.Runner()
        fake = AsyncMock(side_effect=[
            [{"project": {"id": "p-paused", "status": "paused"}, "progress": {"running": 1}}],
            {"project": {"id": "p-paused", "status": "paused"}, "tasks": [{"id": "t1", "status": "running"}]},
            {"ok": True},
        ])
        with patch.object(runner.client, "call", fake):
            await r.reconcile()
        self.assertEqual(fake.call_args_list[-1].args, ("task_update",))
        self.assertEqual(fake.call_args_list[-1].kwargs["action"], "interrupt")


if __name__ == "__main__":
    unittest.main()
