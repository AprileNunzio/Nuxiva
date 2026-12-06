import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
for extra in (ROOT, ROOT / "backend", ROOT / "agenti"):
    if str(extra) not in sys.path:
        sys.path.insert(0, str(extra))

from agenti.agency import agent, blueprint, runner, service, tools, web_verify
from agenti.desktop import sources as desktop_sources


GOOD_SERVER = """from http.server import BaseHTTPRequestHandler
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent / "static"

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path in ("/", "/index.html"):
            body = (ROOT / "index.html").read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(body)
        elif self.path == "/api/products":
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(json.dumps([{"id": 1, "name": "Anello Solitario", "price": 1850}]).encode("utf-8"))
        else:
            self.send_response(404)
            self.end_headers()
"""


class WebVerifyAndAntiLoopTests(unittest.IsolatedAsyncioTestCase):
    def test_validate_artifact_rejects_fake_urls_and_allows_inline_svg(self):
        err = tools._validate_artifact("server.py", "img = 'https://example.com/images/anello.svg'\n" + "# x\n" * 20)
        self.assertIsNotNone(err)
        err2 = tools._validate_artifact("static/index.html", "<img src='https://via.placeholder.com/300'>" + " " * 150)
        self.assertIsNotNone(err2)
        ok = tools._validate_artifact("static/index.html", "<html><body><svg viewBox='0 0 64 64'><circle cx='32' cy='32' r='20'/></svg></body></html>")
        self.assertIsNone(ok)

    async def test_verify_web_app_detects_missing_assets_and_passes_complete_app(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            static = root / "static"
            static.mkdir()
            (static / "index.html").write_text(
                "<!doctype html><html><head><link rel='stylesheet' href='styles.css'></head><body><h1>Atelier</h1><script src='app.js'></script></body></html>",
                encoding="utf-8",
            )
            with patch("agenti.agency.workspace.folder", return_value=root):
                ok_bad, rep_bad = await web_verify.verify_project("proj")
            self.assertFalse(ok_bad)
            self.assertTrue(any("missing local asset" in i for i in rep_bad["issues"]))

            (static / "styles.css").write_text("body { background: #0d0d10; color: #f5efe6; }", encoding="utf-8")
            (static / "app.js").write_text("console.log('Atelier ready');", encoding="utf-8")
            (root / "server.py").write_text(GOOD_SERVER, encoding="utf-8")
            with patch("agenti.agency.workspace.folder", return_value=root):
                ok_good, rep_good = await web_verify.verify_project("proj")
            self.assertTrue(ok_good, rep_good)
            self.assertIn("GET / -> 200 HTML", rep_good["checks"])
            self.assertTrue(any("/api/products -> 200 JSON" in c for c in rep_good["checks"]))

    async def test_agent_antiloop_preserves_written_summary_on_step_cap(self):
        ctx = tools.Context(project_id="p1", folder="proj")
        calls = 0

        async def fake_gen(*args, **kwargs):
            nonlocal calls
            calls += 1
            return {"thought": f"step {calls}", "tool": "write_file", "args": {"path": "static/app.js", "content": "const x = 1;\n" * 15}}

        async def fake_tool(c, name, a):
            if "static/app.js" not in c.written:
                c.written.append("static/app.js")
            return "written static/app.js (195 bytes)"

        brief = {"goal": "shop", "architecture": "stdlib", "mission": "ui", "inputs": "", "language_name": "italiano"}
        task = {"id": "t1", "title": "UI", "role": "frontend", "acceptance": ["app.js"]}
        with patch.object(agent.llm, "generate", side_effect=fake_gen), patch.object(tools, "call", side_effect=fake_tool):
            outcome = await agent.act(brief, task, ctx)
        self.assertIn("static/app.js", outcome.summary)
        self.assertEqual(outcome.steps, agent.MAX_STEPS)

    def test_autonomous_execution_only_blocks_host_destructive_commands(self):
        self.assertFalse(runner._is_host_destructive({"title": "Implementa login con password e token JWT"}, "password_hash = sha256(token)"))
        self.assertTrue(runner._is_host_destructive({"title": "Pulizia disco"}, "rm -rf /var/lib"))

    def test_team_assignees_collects_roles_and_recruited_specialists(self):
        bp = blueprint.parse({
            "title": "Atelier",
            "summary": "E-commerce gioielli",
            "architecture": "Python stdlib + SQLite",
            "roles": [{"id": "frontend", "mission": "UI"}, {"id": "backend", "mission": "API"}],
            "tasks": [{"id": "t1", "title": "Build", "role": "frontend"}],
        }, "Crea un sito e-commerce di gioielli")
        assigned = service._team_assignees(bp, {"specialists": [{"id": "cybersecurity"}]}, goal="Crea un sito e-commerce di gioielli")
        self.assertIn("esperto-web-developer", assigned)
        self.assertIn("esperto-backend-developer", assigned)
        self.assertIn("esperto-ecommerce-seo", assigned)
        self.assertIn("esperto-cybersecurity", assigned)

    def test_person_sync_widget_hidden_when_healthy_and_visible_on_errors(self):
        with patch("agenti.people.focus.sync_card", return_value={"phase": "ok", "errors": 0, "rows": []}):
            self.assertIsNone(desktop_sources.person_sync())
        with patch("agenti.people.focus.sync_card", return_value={"phase": "error", "errors": 1, "rows": [{"key": "google"}]}):
            self.assertEqual(desktop_sources.person_sync()["errors"], 1)


if __name__ == "__main__":
    unittest.main()
