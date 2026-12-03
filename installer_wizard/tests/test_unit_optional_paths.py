import unittest
from pathlib import Path

UNITS = Path(__file__).resolve().parents[2] / "scripts" / "os" / "systemd"
ALWAYS_PRESENT = ("/opt/Nuxiva/", "/var/lib/", "/etc/nuxiva")


class TestUnitOptionalPaths(unittest.TestCase):
    def test_sandbox_paths_that_may_be_missing_are_optional(self):
        for unit in sorted(UNITS.glob("*.service")):
            for line in unit.read_text(encoding="utf-8").splitlines():
                key, _, value = line.partition("=")
                if key not in ("ReadWritePaths", "ReadOnlyPaths", "InaccessiblePaths"):
                    continue
                for path in value.split():
                    with self.subTest(unit=unit.name, path=path):
                        self.assertTrue(path.startswith("-") or path.startswith(ALWAYS_PRESENT))


if __name__ == "__main__":
    unittest.main()
