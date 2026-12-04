import asyncio
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from agenti.devstudio import runner, starters, toolchains, workspace
from agenti.devstudio.workspace import DevError


def _project(kind: str) -> Path:
    folder = Path(tempfile.mkdtemp())
    for relative, content in starters.scaffold(kind, "demo").items():
        workspace.write(folder, relative, content)
    return folder


def _isolation() -> bool:
    program = shutil.which("unshare")
    if not program:
        return False
    return subprocess.run([program, "--net", "--", "true"], capture_output=True, check=False).returncode == 0


def _needs(binary: str):
    return unittest.skipUnless(shutil.which(binary) and _isolation(), f"{binary} o isolamento di rete assenti")


class CatalogTest(unittest.TestCase):
    def test_every_toolchain_is_valid_and_named_by_file(self):
        found = toolchains.load()
        self.assertIn("c_run", found)
        self.assertEqual(set(runner.names()), set(found))

    def test_rejects_unsafe_definitions(self):
        base = {"id": "bad_one", "binary": "cc", "argv": ["-x"]}
        for patch in ({"binary": "/bin/sh"}, {"env_host": ["LD_PRELOAD"]}, {"env": {"lower": "x"}}, {"prepare": ["../x"]}, {"extra": 1}, {"argv": []}):
            with self.assertRaises(toolchains.ToolchainError):
                toolchains.validate({**base, **patch})

    def test_unknown_check_and_missing_manifest_file(self):
        folder = Path(tempfile.mkdtemp())
        with self.assertRaises(DevError):
            runner.command("nope", folder, "")
        with self.assertRaises(DevError):
            runner.command("rust_check", folder, "")


class BuildTest(unittest.TestCase):
    @_needs("cc")
    def test_c_program_compiles_and_runs(self):
        code, output = asyncio.run(runner.run("c_run", _project("c_cli"), "main.c"))
        self.assertEqual((code, output.strip()), (0, "ok"))

    @_needs("cc")
    def test_c_warning_fails_the_build(self):
        folder = _project("c_cli")
        workspace.write(folder, "main.c", "int main(void)\n{\n    int unused;\n    return 0;\n}\n")
        code, _ = asyncio.run(runner.run("c_build", folder, "main.c"))
        self.assertNotEqual(code, 0)

    @_needs("cargo")
    def test_rust_project_checks_and_tests(self):
        folder = _project("rust_cli")
        self.assertEqual(asyncio.run(runner.run("rust_check", folder))[0], 0)
        self.assertEqual(asyncio.run(runner.run("rust_tests", folder))[0], 0)

    @_needs("go")
    def test_go_project_builds_and_tests(self):
        folder = _project("go_cli")
        self.assertEqual(asyncio.run(runner.run("go_build", folder))[0], 0)
        self.assertEqual(asyncio.run(runner.run("go_tests", folder))[0], 0)

    @_needs("cc")
    def test_network_is_isolated(self):
        folder = _project("c_cli")
        workspace.write(folder, "net.c", '#include <sys/socket.h>\n#include <netinet/in.h>\n#include <arpa/inet.h>\n#include <unistd.h>\nint main(void)\n{\n    int s = socket(AF_INET, SOCK_STREAM, 0);\n    struct sockaddr_in a = {0};\n    a.sin_family = AF_INET;\n    a.sin_port = htons(80);\n    inet_pton(AF_INET, "1.1.1.1", &a.sin_addr);\n    int r = connect(s, (struct sockaddr *)&a, sizeof a);\n    close(s);\n    return r == 0 ? 1 : 0;\n}\n')
        code, output = asyncio.run(runner.run("c_run", folder, "net.c"))
        self.assertEqual(code, 0, output)
