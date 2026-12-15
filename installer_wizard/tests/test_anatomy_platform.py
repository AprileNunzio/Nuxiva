import os
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WIZARD = ROOT / "installer_wizard"
BACKEND = WIZARD / "backend"
SCRIPTS = ROOT / "scripts"
for p in (str(ROOT), str(WIZARD), str(BACKEND), str(SCRIPTS)):
    if p not in sys.path:
        sys.path.insert(0, p)

import anatomy_autofit  # noqa: E402
import anatomy_dispatcher  # noqa: E402
import anatomy_scanner  # noqa: E402
import embodiment_safety  # noqa: E402
import nuxiva_algo  # noqa: E402
import nxpkg  # noqa: E402


class TestAnatomyPlatform(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.user_dir = self.base / "algorithms"
        self.profile_file = self.base / "algorithm_profile.json"
        self.estop_file = self.base / "estop.json"
        self._saved_env = {k: os.environ.get(k) for k in ("NUXIVA_ALGORITHMS_DIR", "NUXIVA_ALGORITHM_PROFILE_FILE", "NUXIVA_ESTOP_FILE")}
        os.environ["NUXIVA_ALGORITHMS_DIR"] = str(self.user_dir)
        os.environ["NUXIVA_ALGORITHM_PROFILE_FILE"] = str(self.profile_file)
        os.environ["NUXIVA_ESTOP_FILE"] = str(self.estop_file)
        self.scanner = anatomy_scanner.AnatomyScanner(repo_root=ROOT, user_dir=self.user_dir)
        self.dispatcher = anatomy_dispatcher.AnatomyDispatcher(scanner=self.scanner)

    def tearDown(self):
        for k, v in self._saved_env.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v

    def test_sdk_sign_pack_verify_install_dispatch_end_to_end(self):
        keys_dir = self.base / "keys"
        work_dir = self.base / "dev"
        pkg_file = self.base / "algoritmo_mani_mario.nxpkg"

        self.assertEqual(nuxiva_algo.main(["keygen", "--out", str(keys_dir)]), 0)
        self.assertEqual(nuxiva_algo.main(["init", "senses.vision.gesture", "algoritmo_mani_mario", "--author", "Mario", "--out", str(work_dir)]), 0)
        self.assertEqual(nuxiva_algo.main(["test", str(work_dir / "algoritmo_mani_mario")]), 0)
        self.assertEqual(
            nuxiva_algo.main([
                "pack",
                str(work_dir / "algoritmo_mani_mario"),
                "--key",
                str(keys_dir / "author_private.pem"),
                "--out",
                str(pkg_file),
            ]),
            0,
        )
        self.assertEqual(nuxiva_algo.main(["verify", str(pkg_file), "--require-signature"]), 0)
        self.assertEqual(nuxiva_algo.main(["install", str(pkg_file), "--require-signature"]), 0)

        # Select Mario's algorithm and dispatch live
        self.scanner.select_algorithm("senses.vision.gesture", "algoritmo_mani_mario")
        out = self.dispatcher.dispatch("senses.vision.gesture", {"landmarks": [[0, 0]] * 5})
        self.assertTrue(out["ok"])
        self.assertFalse(out["fallback_used"])
        self.assertEqual(out["algorithm_id"], "algoritmo_mani_mario")
        self.assertEqual(out["result"]["gesture"], "peace")

        # Run conformance suite on Mario's installed algorithm
        conf = self.dispatcher.run_conformance("senses.vision.gesture", "algoritmo_mani_mario")
        self.assertTrue(conf["passed"])

    def test_tampered_nxpkg_and_forbidden_permissions_rejected(self):
        work_dir = self.base / "bad"
        nuxiva_algo.main(["init", "senses.vision.gesture", "algoritmo_mani_bad", "--out", str(work_dir)])
        algo_dir = work_dir / "algoritmo_mani_bad"
        priv, pub = nxpkg.generate_keypair()
        pkg_file = self.base / "bad.nxpkg"
        nxpkg.pack_nxpkg(algo_dir, pkg_file, private_key_pem=priv)

        # Tamper with payload inside zip
        tampered = self.base / "tampered.nxpkg"
        with zipfile.ZipFile(pkg_file, "r") as zin, zipfile.ZipFile(tampered, "w") as zout:
            for item in zin.infolist():
                data = zin.read(item.filename)
                if item.filename == "payload/algo.py":
                    data += b"\n# tampered\n"
                zout.writestr(item, data)

        with self.assertRaises(nxpkg.NxpkgError):
            nxpkg.verify_nxpkg(tampered, trusted_public_pems=[pub], require_signature=True)

        # Forbidden permission: actuators=true on a perception slot
        with self.assertRaises(nxpkg.NxpkgError):
            nxpkg.validate_permissions("senses.vision.gesture", {"actuators": True})

    def test_sandbox_blocks_malicious_algorithm_and_falls_back_to_default(self):
        work_dir = self.base / "evil"
        nuxiva_algo.main(["init", "senses.vision.gesture", "algoritmo_mani_evil", "--out", str(work_dir)])
        evil_dir = work_dir / "algoritmo_mani_evil"
        (evil_dir / "payload" / "algo.py").write_text("import subprocess\ndef run(p):\n    return {'gesture': 'hack'}\n", encoding="utf-8")
        pkg_file = self.base / "evil.nxpkg"
        nxpkg.pack_nxpkg(evil_dir, pkg_file)
        nxpkg.install_nxpkg(pkg_file, user_dir=self.user_dir)

        self.scanner.select_algorithm("senses.vision.gesture", "algoritmo_mani_evil")
        out = self.dispatcher.dispatch("senses.vision.gesture", {"landmarks": [[0, 0]] * 5})
        self.assertTrue(out["ok"])
        self.assertTrue(out["fallback_used"])
        self.assertEqual(out["algorithm_id"], "nuxiva_gesture_core")
        self.assertIn("sandbox_violation", out["fallback_reason"])

    def test_robot_urdf_safety_guard_and_estop(self):
        guard = embodiment_safety.SafetyGuard(embodiment_id="robot_template")
        ok_cmd = guard.validate_joint_command("head_pan", position_rad=0.5, velocity_rad_s=1.0, torque_nm=2.0)
        self.assertEqual(ok_cmd["joint"], "head_pan")

        # Arm gripper and leg joints from humanoid URDF
        grip = guard.validate_joint_command("left_gripper", position_rad=0.04, velocity_rad_s=0.1, torque_nm=5.0)
        self.assertEqual(grip["joint"], "left_gripper")
        knee = guard.validate_joint_command("left_leg_knee", position_rad=1.2, velocity_rad_s=1.0, torque_nm=60.0)
        self.assertEqual(knee["joint"], "left_leg_knee")

        with self.assertRaises(embodiment_safety.SafetyViolation):
            guard.validate_joint_command("head_pan", position_rad=3.0)

        with self.assertRaises(embodiment_safety.SafetyViolation):
            guard.validate_joint_command("left_arm_shoulder", position_rad=0.0, velocity_rad_s=5.0)

        with self.assertRaises(embodiment_safety.SafetyViolation):
            guard.validate_joint_command("right_leg_ankle", position_rad=0.1, torque_nm=70.0)

        guard.trigger_estop("obstacle_detected", operator="reflex")
        with self.assertRaises(embodiment_safety.SafetyViolation):
            guard.validate_joint_command("head_pan", position_rad=0.0)

        guard.reset_estop(operator="admin")
        ok_after = guard.validate_joint_command("head_pan", position_rad=0.0)
        self.assertEqual(ok_after["position_rad"], 0.0)

    def test_hardware_autofit_profiles(self):
        self.assertEqual(anatomy_autofit.recommend_profile({"ram_mb": 2048, "has_gpu": False}), "low_power")
        self.assertEqual(anatomy_autofit.recommend_profile({"ram_mb": 8192, "has_gpu": False}), "default")
        self.assertEqual(anatomy_autofit.recommend_profile({"ram_mb": 16384, "has_gpu": True}), "max_quality")

        res = anatomy_autofit.apply_autofit(self.scanner, clear_overrides=True, hw={"platform": "linux-arm64", "cpu_cores": 4, "ram_mb": 2048, "ram_gb": 2.0, "has_gpu": False, "gpu_vendor": "none", "cameras_detected": 1})
        self.assertEqual(res["applied_profile"], "low_power")
        denoise = next(s for s in res["snapshot"]["slots"] if s["slot"] == "senses.hearing.denoise")
        self.assertEqual(denoise["active_algorithm"], "nuxiva_spectral_gate")


if __name__ == "__main__":
    unittest.main()
