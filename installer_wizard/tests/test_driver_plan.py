import asyncio
import unittest

from backend import driver_plan

GT710 = {"vendor_id": "10de", "name": "NVIDIA GeForce GT 710", "driver": "nouveau", "state": "driver_missing"}
INTEL = {"vendor_id": "8086", "name": "Intel HD 530", "driver": "i915", "state": "driver_ready"}
AMD = {"vendor_id": "1002", "name": "AMD Radeon", "driver": "radeon", "state": "driver_missing"}
POLICY_OK = "nvidia-driver:\n  Installed: (none)\n  Candidate: 550.1-1\n"
POLICY_NONE = "nvidia-driver:\n  Installed: (none)\n  Candidate: (none)\n"


def runner(available):
    async def run(*cmd, timeout=60):
        return (0, "x:\n  Candidate: 1.0\n") if cmd[-1] in available else (0, POLICY_NONE)
    return run


class DriverPlanTest(unittest.TestCase):
    def plan(self, gpu, available, sources="deb x main", ask=None):
        return asyncio.run(driver_plan.make_plan(gpu, runner(available), sources, "6.12.0", ask))

    def test_kernel_native_driver_needs_nothing(self):
        self.assertEqual(self.plan(INTEL, [])["status"], "ready")

    def test_missing_repository_components_are_reported(self):
        plan = self.plan(GT710, [], "deb x main non-free-firmware")
        self.assertEqual(plan["status"], "needs_repository")
        self.assertEqual(plan["steps"], [])
        self.assertTrue(any("contrib, non-free" in note for note in plan["notes"]))

    def test_nvidia_without_packaged_driver_is_unsupported(self):
        plan = self.plan(GT710, [], "deb x main contrib non-free")
        self.assertEqual(plan["status"], "unsupported")
        self.assertEqual(plan["steps"], [])

    def test_nvidia_with_driver_is_installable_without_reboot_step(self):
        plan = self.plan(GT710, ["nvidia-driver"], "deb x main contrib non-free")
        self.assertEqual(plan["status"], "installable")
        self.assertEqual(plan["packages"], ["nvidia-driver"])
        self.assertTrue(plan["needs_reboot"])
        self.assertTrue(all("reboot" not in " ".join(step) for step in plan["steps"]))

    def test_agent_can_only_pick_among_found_packages(self):
        async def ask(gpu, options):
            return "rm-rf-everything"
        plan = self.plan(GT710, ["nvidia-driver", "nvidia-tesla-470-driver"], ask=ask)
        self.assertEqual(plan["packages"], ["nvidia-driver"])

    def test_amd_needs_only_firmware(self):
        plan = self.plan(AMD, ["firmware-amd-graphics"])
        self.assertEqual(plan["packages"], ["firmware-amd-graphics"])

    def test_unsafe_package_names_are_rejected(self):
        self.assertFalse(driver_plan.allowed("nvidia-driver; rm -rf /"))
        self.assertFalse(driver_plan.allowed("curl"))
        self.assertTrue(driver_plan.allowed("nvidia-driver"))
        self.assertFalse(driver_plan.validate({"packages": ["bash"]}))

    def test_parse_candidate_handles_none(self):
        self.assertEqual(driver_plan.parse_candidate(POLICY_NONE), "")
        self.assertEqual(driver_plan.parse_candidate(POLICY_OK), "550.1-1")


if __name__ == "__main__":
    unittest.main()
