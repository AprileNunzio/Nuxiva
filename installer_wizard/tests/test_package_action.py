import asyncio
import unittest
from unittest import mock

from agenti.actions import packages


class PackageActionTest(unittest.TestCase):
    def test_a_description_instead_of_a_package_name_is_passed_on(self):
        async def missing(*_a, **_k):
            return 100, ""

        with mock.patch.object(packages, "sh", missing), \
                mock.patch.object(packages, "llm", mock.AsyncMock(return_value={"package": ""})):
            with self.assertRaises(LookupError):
                asyncio.run(packages.package_action("installa il programma open source per modellare in 3D"))

    def test_an_exact_package_already_installed_is_reported(self):
        async def shell(*args, **_k):
            return (0, "install ok installed 4.2") if args[0] == "dpkg-query" else (0, "")

        with mock.patch.object(packages, "sh", shell):
            speech, _ = asyncio.run(packages.package_action("installa blender"))
        self.assertIn("blender", speech)
        self.assertIn("4.2", speech)


if __name__ == "__main__":
    unittest.main()
