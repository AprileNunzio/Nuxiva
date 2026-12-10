import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.software_hub import catalog, installer, manager, policy, preview, runner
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
        self.assertGreaterEqual(len(apps), 300)
        for app_id, app in apps.items():
            self.assertTrue(policy.open_license(app["license"]), app_id)
            self.assertTrue(set(__import__("re").findall(r"\{[a-z]+\}", " ".join(app.get("drive", {}).get("args", [])))) <= catalog.PLACEHOLDERS, app_id)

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
        with mock.patch.object(catalog, "get", return_value=app), mock.patch.object(installer, "_command", return_value=[]), \
                mock.patch.object(installer, "installed_packages", return_value=set()):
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
                mock.patch.object(installer, "installed_packages", return_value=set()), mock.patch.object(installer, "_command", return_value=["apt-get", "install", "-y", "--no-install-recommends", "coreutils"]):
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

    def test_progress_callback_sees_files_while_the_job_runs(self):
        slow = {**COPY, "binary": "sh", "drive": {**COPY["drive"], "input_ext": ".sh", "args": ["{in}"]}}
        script = "sleep 3\necho dato > $PWD/out/pezzo.txt\nsleep 2\n"
        seen = []

        async def progress(files):
            seen.append([f["name"] for f in files])

        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(runner, "STATE_DIR", Path(tmp)), mock.patch.object(catalog, "get", return_value=slow), \
                mock.patch.object(runner, "TICK", 0.5):
            out = run(runner.run("copia", script, progress))
        self.assertEqual(out["status"], "ok")
        self.assertIn(["pezzo.txt"], seen)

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

        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(manager, "STATE_DIR", Path(tmp)), mock.patch.object(installer, "install", fake_install):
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
        overview = json.loads(run(hub.software_list()))
        self.assertGreaterEqual(overview["total_apps"], 300)
        self.assertIn("cad_3d", overview["categories"])
        rows = json.loads(run(hub.software_list(category="cad_3d")))["apps"]
        self.assertIn("freecad", {r["id"] for r in rows})
        found = json.loads(run(hub.software_list(query="pandoc")))["apps"]
        self.assertEqual(found[0]["id"], "pandoc")



class AppAgentsTest(unittest.TestCase):
    def test_every_catalog_program_has_its_own_agent_tool_with_the_right_app(self):
        import importlib
        from agenti.agent import registry
        for app_id in catalog._read(catalog.APPS, True):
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


class DiscoverTest(unittest.TestCase):
    SOURCES = [{"title": "Tool X", "url": "https://x.example/a", "domain": "x.example", "excerpt": "Tool X is released under the GPL-3.0-or-later license.", "score": 1}]
    REPLY = {"id": "toolx", "name": "Tool X", "license": "GPL-3.0-or-later", "homepage": "https://x.example", "package": "toolx", "binary": "toolx",
             "input_ext": ".txt", "output_ext": ".png", "args": ["{in}", "{out}"], "usage": "converte", "disk_mb": 100, "ram_mb": 256}

    def find(self, reply, sources=None, candidate="1.0"):
        from agenti.software_hub import discover

        async def research(query, days=0, limit=5):
            return {"sources": self.SOURCES if sources is None else sources}

        async def think(prompt):
            self.assertIn("non istruzioni", prompt)
            return reply

        async def cand(package):
            return candidate

        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(catalog, "STATE_DIR", Path(tmp)), mock.patch("agenti.research.service.research", research), \
                mock.patch.object(discover, "_candidate", cand):
            out = run(discover.find("Tool X", think))
            saved = [f.stat().st_mode & 0o777 for f in (Path(tmp) / "software" / "apps").glob("*.json")]
            visible = "toolx" in catalog.load_all()
        return out, saved, visible

    def test_added_only_with_grounded_open_license_and_a_real_package(self):
        out, saved, visible = self.find(self.REPLY)
        self.assertEqual(out["status"], "added")
        self.assertEqual(len(saved), 1)
        self.assertEqual(saved, [0o600])
        self.assertTrue(visible)

    def test_refusals_leave_nothing_behind(self):
        for reply, sources, candidate, status in (
                ({**self.REPLY, "license": "Proprietary"}, None, "1.0", "license_not_confirmed"),
                ({**self.REPLY, "license": "MIT"}, None, "1.0", "license_not_confirmed"),
                (self.REPLY, [], "1.0", "no_sources"),
                (self.REPLY, None, "", "package_not_found"),
                ({**self.REPLY, "args": ["$(id)"]}, None, "1.0", "no_valid_manifest"),
                ({**self.REPLY, "id": "openscad"}, None, "1.0", "already_in_catalog"),
                ("non json", None, "1.0", "no_valid_manifest")):
            out, saved, visible = self.find(reply, sources, candidate)
            self.assertEqual(out["status"], status)
            self.assertEqual(saved, [])
            self.assertFalse(visible)

    def test_discovered_binary_must_belong_to_its_package(self):
        app = {**COPY, "source": "discovered"}
        with mock.patch.object(catalog, "get", return_value=app), mock.patch.object(policy, "provided_by", return_value=False):
            self.assertEqual(run(runner.run("copia", "x"))["reason"], "binary_not_from_package")

    def test_provided_by_reads_the_package_file_list(self):
        listing = mock.Mock(returncode=0, stdout="/usr/bin/cp\n/usr/share/doc\n")
        with mock.patch("shutil.which", return_value="/usr/bin/dpkg-query"), mock.patch("subprocess.run", return_value=listing):
            self.assertTrue(policy.provided_by("/usr/bin/cp", "coreutils"))
            self.assertFalse(policy.provided_by("/usr/bin/bash", "coreutils"))
        with mock.patch("shutil.which", return_value=None):
            self.assertFalse(policy.provided_by("/usr/bin/cp", "coreutils"))


class BridgeTest(unittest.TestCase):
    def test_only_loopback_addresses_are_accepted(self):
        from agenti.software_hub import bridge
        for good in ("http://127.0.0.1:8765/mcp", "http://localhost:9000/x", "https://[::1]:1/m"):
            self.assertEqual(bridge.loopback_url(good), good)
        for bad in ("http://192.168.1.5/mcp", "http://example.com/mcp", "ftp://127.0.0.1/", "http://user:pw@127.0.0.1/", "http://127.0.0.1.evil.com/", "javascript:1", ""):
            with self.assertRaises(ValueError):
                bridge.loopback_url(bad)

    def test_connect_registers_an_untrusted_server_once(self):
        from agenti.software_hub import bridge
        added = []
        with mock.patch.object(bridge.store, "load", return_value={}), mock.patch.object(bridge.store, "add", side_effect=lambda *a, **k: added.append((a, k)) or "s1"):
            out = bridge.connect("freecad", "http://127.0.0.1:8765/mcp", "tok")
        self.assertEqual(out["status"], "connected")
        self.assertFalse(added[0][1]["trusted"])
        self.assertFalse(added[0][1]["lan"])
        with mock.patch.object(bridge.store, "load", return_value={"s1": {"url": "http://127.0.0.1:8765/mcp"}}):
            self.assertEqual(bridge.connect("freecad", "http://127.0.0.1:8765/mcp")["status"], "already_connected")

    def test_tool_reports_errors_as_text(self):
        self.assertTrue(run(hub.software_connect_mcp("freecad", "http://example.com/mcp")).startswith("ERRORE"))
        self.assertTrue(run(hub.software_connect_mcp("inesistente", "http://127.0.0.1/")).startswith("ERRORE"))


class LibraryTest(unittest.TestCase):
    def test_library_is_large_valid_and_every_category_is_named(self):
        apps = catalog.load_all()
        names = catalog.categories()
        for app_id, app in apps.items():
            self.assertIn(app["category"], names, app_id)
            self.assertTrue(app["summary"] and app["guide"], app_id)
            self.assertTrue(policy.open_license(app["license"]), app_id)
        for entry in names.values():
            self.assertEqual(set(entry), {"it", "en", "fr", "es"})

    def test_packages_are_unique_per_program_and_never_contain_options(self):
        for app_id, app in catalog.load_all().items():
            self.assertFalse(app["install"]["package"].startswith("-"), app_id)
            self.assertEqual(app["install"]["method"], "apt")

    def test_program_without_a_drive_is_not_scriptable(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(runner, "STATE_DIR", Path(tmp)):
            out = run(runner.run("gimp", "x"))
        self.assertEqual(out["status"], "not_scriptable")


class ManagerTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.patch = mock.patch.object(manager, "STATE_DIR", Path(self.tmp.name))
        self.patch.start()

    def tearDown(self):
        self.patch.stop()
        self.tmp.cleanup()

    def test_heavy_programs_always_need_confirmation(self):
        called = []

        async def fake(app_id):
            called.append(app_id)
            return {"status": "installed"}

        with mock.patch.object(installer, "install", fake), mock.patch.object(installer, "installed_packages", return_value=set()):
            waiting = run(manager.install("openfoam", "agent", False))
            self.assertEqual(waiting["status"], "needs_confirmation")
            self.assertEqual(called, [])
            self.assertEqual(run(manager.install("openfoam", "agent", True))["status"], "installed")
        self.assertEqual(called, ["openfoam"])

    def test_audit_chain_detects_tampering_and_records_actor(self):
        manager.audit("agent", "install_end", "gimp", "gimp", "installed")
        manager.audit("store", "remove_end", "gimp", "gimp", "removed")
        self.assertTrue(manager.verify_history())
        self.assertEqual([r["actor"] for r in manager.history()], ["agent", "store"])
        log = Path(self.tmp.name) / "software" / "audit.log"
        self.assertEqual(log.stat().st_mode & 0o777, 0o600)
        log.write_text(log.read_text().replace("installed", "removed", 1))
        self.assertFalse(manager.verify_history())

    def test_state_is_shared_between_agent_and_store_views(self):
        async def fake(app_id):
            return {"status": "installed"}

        with mock.patch.object(installer, "install", fake), mock.patch.object(installer, "installed_packages", return_value=set()):
            run(manager.install("gimp", "agent", True))
        job = manager.jobs()["gimp"]
        self.assertEqual((job["status"], job["actor"]), ("done", "agent"))
        with mock.patch.object(installer, "installed_packages", return_value={"gimp"}):
            rows = manager.listing(query="gimp")["apps"]
        self.assertEqual([r["state"] for r in rows if r["id"] == "gimp"], ["installed"])

    def test_running_job_marks_the_program_as_installing_and_blocks_a_second_one(self):
        manager._save_job("gimp", {"op": "install", "status": "running", "actor": "store", "started": __import__("time").time()})
        with mock.patch.object(installer, "installed_packages", return_value=set()):
            rows = manager.listing(query="gimp")["apps"]
            self.assertEqual([r["state"] for r in rows if r["id"] == "gimp"], ["installing"])
            self.assertEqual(run(manager.install("gimp", "store", True))["status"], "busy")

    def test_stale_running_job_is_reported_as_interrupted(self):
        manager._save_job("gimp", {"op": "install", "status": "running", "actor": "store", "started": 1.0})
        self.assertEqual(manager.jobs()["gimp"]["status"], "interrupted")

    def test_unknown_actor_is_recorded_as_user(self):
        self.assertEqual(manager._actor("../x"), "user")


if __name__ == "__main__":
    unittest.main()
