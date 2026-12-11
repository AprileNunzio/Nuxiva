import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.musicstudio import commands, service, store
from agenti.shares import archive
from agenti.tasks import registry as registry_module
from agenti.tasks.registry import registry


class Sandbox(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        registry._items = None
        for target in (mock.patch.object(registry_module, "FILE", self.root / "tasks.json"), mock.patch.object(store, "DIRECTORY", self.root / "store"), mock.patch.object(archive, "ROOT", self.root / "share")):
            target.start()
            self.addCleanup(target.stop)
        service.jobs.clear()
        commands.state["active"] = ""
