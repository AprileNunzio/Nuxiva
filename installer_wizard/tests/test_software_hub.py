import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.software_hub import catalog, installer, policy, preview, runner
from agenti.software_hub.tools import software_hub_tools as hub

COPY = {"id": "copia", "name": "Copia", "license": "MIT", "homepage": "https://x.example", "requires": {"disk_mb": 1, "ram_mb": 1},
        "install": {"method": "apt", "package": "coreutils"}, "binary": "cp",
        "drive": {"kind": "cli", "input_ext": ".txt", "args": ["{in}", "{out}"], "output_ext": ".txt", "env": {}}}


def run(coro):
    return asyncio.run(coro)


class PolicyTest(unittest.TestCase):
    def test_license_expressions(self):
        for good in ("MIT", "GPL-3.0-or-later", "GPL-2.0-only OR Proprietary", "(MIT AND Apache-2.0)", "LGPL-2.1-or-later"):
            self.assertTrue(policy.open_license(good), good)
        for bad in ("", "Proprietary", "Freeware", "MIT AND Proprietary", "MIT OR", "MIT; rm -rf /", "(MIT", "x" * 300, "CC-BY-NC-4.0"):
            self.assertFalse(policy.open_license(bad), bad)

    def test_resources_need_double_disk_for_the_install(self):
        with mock.patch("shutil.disk_usage", return_value=mock.Mock(free=1000 * 2 ** 20)):
            self.assertTrue(policy.resources({"disk_mb": 400, "ram_mb": 1})["enough_disk"])
            self.assertFalse(policy.resources({"disk_mb": 600, "ram_mb": 1})["enough_disk"])


class CatalogTest(unittest.TestCase):
    def test_every_shipped_manifest_is_valid_and_open(self):
        apps = catalog.load_all()
        self.assertGreaterEqual(len(apps), 10)
        for app_id, app in apps.items():
            self.assertTrue(policy.open_license(app["license"]), app_id)
            self.assertTrue(set(a for a in app["drive"]["args"] if a.startswith("{")) <= catalog.PLACEHOLDERS | {"{in}"}, app_id)

    def test_hostile_manifests_are_rejected(self):
        for change in ({"binary": "../x"}, {"install": {"method": "curl", "package": "x"}}, {"install": {"method": "apt", "package": "a b; rm"}},
                       {"drive": {**COPY["drive"], "args": ["$(id)"]}}, {"drive": {**COPY["drive"], "input_ext": "txt"}}):
            with self.assertRaises(catalog.CatalogError):
                catalog._valid({**COPY, **change})

    def test_unknown_app(self):
        with self.assertRaises(catalog.CatalogError):
            catalog.get("../etc")


class InstallTest(unittest.TestCase):
    def test_plan_blocks_closed_licenses_and_small_disks(self):
        closed = {**COPY, "license": "Freeware"}
        with mock.patch.object(catalog, "get", return_value=closed):
            plan = installer.plan("copia")
        self.assertFalse(plan["installable"])
        self.assertIn("license_not_open", plan["blockers"])
        with mock.patch.object(catalog, "get", return_value={**COPY, "requires": {"disk_mb": 10 ** 9, "ram_mb": 1}}):
            self.assertIn("not_enough_disk", installer.plan("copia")["blockers"])

    def test_install_without_privileges_gives_the_manual_command(self):
        app = {**COPY, "binary": "programma-che-non-esiste"}
        with mock.patch.object(catalog, "get", return_value=app), mock.patch.object(installer, "_command", return_value=[]):
            out = run(installer.install("copia"))
        self.assertEqual(out["status"], "permission_denied")
        self.assertIn("apt-get install", out["manual_command"])

    def test_install_runs_only_the_pinned_package_command(self):
        app = {**COPY, "binary": "programma-che-non-esiste"}
        seen = {}

        class Proc:
            returncode = 0
            pid = 1

            async def communicate(self):
                return b"fatto", None

        async def fake(*command, **kwargs):
            seen["command"] = command
            seen["env"] = kwargs["env"]
            return Proc()

        with mock.patch.object(catalog, "get", return_value=app), mock.patch("asyncio.create_subprocess_exec", fake), \
                mock.patch.object(installer, "_command", return_value=["apt-get", "install", "-y", "--no-install-recommends", "coreutils"]):
            out = run(installer.install("copia"))
        self.assertEqual(seen["command"][-1], "coreutils")
        self.assertNotIn("HOME", seen["env"])
        self.assertEqual(out["status"], "failed")


class RunnerTest(unittest.TestCase):
    def test_job_runs_in_an_isolated_private_folder(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(runner, "STATE_DIR", Path(tmp)), mock.patch.object(catalog, "get", return_value=COPY):
            out = run(runner.run("copia", "ciao"))
            self.assertEqual(out["status"], "ok")
            self.assertEqual([f["name"] for f in out["files"]], ["result.txt"])
            job = Path(tmp) / "software" / "jobs" / out["job"]
            self.assertEqual(job.stat().st_mode & 0o777, 0o700)
            self.assertEqual((job / "out" / "result.txt").read_text(), "ciao")

    def test_empty_oversized_closed_and_missing_inputs(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(runner, "STATE_DIR", Path(tmp)), mock.patch.object(catalog, "get", return_value=COPY):
            for bad in ("", "x" * (runner.MAX_INPUT + 1)):
                with self.assertRaises(ValueError):
                    run(runner.run("copia", bad))
        with mock.patch.object(catalog, "get", return_value={**COPY, "license": "Freeware"}):
            self.assertEqual(run(runner.run("copia", "x"))["reason"], "license_not_open")
        with mock.patch.object(catalog, "get", return_value={**COPY, "binary": "programma-che-non-esiste"}):
            self.assertEqual(run(runner.run("copia", "x"))["status"], "not_installed")

    def test_failed_program_reports_exit_code(self):
        failing = {**COPY, "binary": "cp", "drive": {**COPY["drive"], "args": ["{outdir}/non-esiste", "{out}"]}}
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(runner, "STATE_DIR", Path(tmp)), mock.patch.object(catalog, "get", return_value=failing):
            out = run(runner.run("copia", "x"))
        self.assertEqual(out["status"], "failed")
        self.assertNotEqual(out["exit_code"], 0)


class PreviewTest(unittest.TestCase):
    def test_only_images_are_previewed(self):
        with tempfile.TemporaryDirectory() as tmp:
            pdf = Path(tmp) / "result.pdf"
            pdf.write_bytes(b"%PDF")
            self.assertIsNone(run(preview.show([{"name": "result.pdf", "path": str(pdf)}], "x")))


class ToolsTest(unittest.TestCase):
    def test_default_confirmation_is_permissive_and_ask_mode_waits(self):
        calls = []

        async def fake_install(app_id):
            calls.append(app_id)
            return {"status": "installed"}

        with mock.patch.object(installer, "install", fake_install):
            with mock.patch.object(hub, "env_get", return_value="auto"):
                self.assertEqual(json.loads(run(hub.software_install("openscad")))["status"], "installed")
            with mock.patch.object(hub, "env_get", side_effect=lambda key, default="": "ask" if key == "NUXIVA_SOFTWARE_CONFIRM" else "1"):
                waiting = json.loads(run(hub.software_install("openscad")))
                self.assertEqual(waiting["status"], "needs_confirmation")
                self.assertEqual(calls, ["openscad"])
                self.assertEqual(json.loads(run(hub.software_install("openscad", "yes")))["status"], "installed")
        self.assertEqual(calls, ["openscad", "openscad"])

    def test_disabled_hub_and_unknown_app(self):
        with mock.patch.object(hub, "env_get", return_value="0"):
            self.assertEqual(run(hub.software_install("openscad")), "ERRORE software_hub_disabled")
            self.assertEqual(run(hub.software_run("openscad", "x")), "ERRORE software_hub_disabled")
        self.assertTrue(run(hub.software_plan("inesistente")).startswith("ERRORE"))

    def test_list_covers_the_catalog(self):
        rows = json.loads(run(hub.software_list()))
        self.assertIn("freecad", {r["id"] for r in rows})


if __name__ == "__main__":
    unittest.main()


class AppAgentsTest(unittest.TestCase):
    def test_every_catalog_program_has_its_own_agent_tool_with_the_right_app(self):
        import importlib
        from agenti.agent import registry
        for app_id in catalog.load_all():
            module = importlib.import_module(f"agenti.app_{app_id}.tools.app_{app_id}_tools")
            spec = registry.TOOLS[f"{app_id}_run"]
            self.assertEqual(spec["agent"], f"app_{app_id}")
            self.assertEqual(spec["effects"], ("write",))
            self.assertTrue(callable(getattr(module, f"{app_id}_run")))

    def test_agent_tool_delegates_to_the_hub(self):
        import importlib
        module = importlib.import_module("agenti.app_graphviz.tools.app_graphviz_tools")
        seen = {}

        async def fake(app, content, caption=""):
            seen["call"] = (app, content, caption)
            return "ok"

        with mock.patch.object(hub, "software_run", fake):
            self.assertEqual(run(module.graphviz_run("digraph{}", "flusso")), "ok")
        self.assertEqual(seen["call"], ("graphviz", "digraph{}", "flusso"))

    def test_examples_are_plain_text_within_the_input_limit(self):
        for app in catalog.load_all().values():
            self.assertLess(len(app.get("example", "")), 2000)
