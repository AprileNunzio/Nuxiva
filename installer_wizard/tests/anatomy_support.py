import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WIZARD = ROOT / "installer_wizard"
BACKEND = WIZARD / "backend"
SCRIPTS = ROOT / "scripts"
for p in (str(ROOT), str(WIZARD), str(BACKEND), str(SCRIPTS)):
    if p not in sys.path:
        sys.path.insert(0, p)

import anatomy_dispatcher  # noqa: E402
import anatomy_scanner  # noqa: E402
import nuxiva_algo  # noqa: E402
import nxpkg  # noqa: E402

SLOT = "senses.vision.gesture"


class WorkspaceCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.user_dir = self.base / "algorithms"
        self.signers = self.base / "signers"
        self._saved = {k: os.environ.get(k) for k in ("NUXIVA_ALGORITHMS_DIR", "NUXIVA_ALGORITHM_PROFILE_FILE", "NUXIVA_TRUSTED_SIGNERS_DIR", "NUXIVA_OFFICIAL_SIGNERS_DIR")}
        os.environ["NUXIVA_ALGORITHMS_DIR"] = str(self.user_dir)
        os.environ["NUXIVA_ALGORITHM_PROFILE_FILE"] = str(self.base / "profile.json")
        os.environ["NUXIVA_TRUSTED_SIGNERS_DIR"] = str(self.signers)
        os.environ["NUXIVA_OFFICIAL_SIGNERS_DIR"] = str(self.base / "official")
        self.scanner = anatomy_scanner.AnatomyScanner(repo_root=ROOT, user_dir=self.user_dir)
        self.dispatcher = anatomy_dispatcher.AnatomyDispatcher(scanner=self.scanner)

    def tearDown(self):
        for k, v in self._saved.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v

    def make_algo(self, algo_id, code=None, version=None, manifest_edit=None):
        work = self.base / f"dev_{algo_id}_{version or 'x'}"
        nuxiva_algo.main(["init", SLOT, algo_id, "--out", str(work)])
        directory = work / algo_id
        if code is not None:
            (directory / "payload" / "algo.py").write_text(code, encoding="utf-8")
        manifest = directory / "manifest.toml"
        text = manifest.read_text(encoding="utf-8")
        if version:
            import re
            text = re.sub(r'version = "[^"]*"', f'version = "{version}"', text, count=1)
        if manifest_edit:
            text = manifest_edit(text)
        manifest.write_text(text, encoding="utf-8")
        return directory

    def pack(self, directory, name, key=None):
        out = self.base / f"{name}.nxpkg"
        nxpkg.pack_nxpkg(directory, out, private_key_pem=key)
        return out
