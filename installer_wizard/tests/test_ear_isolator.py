import hashlib
import math
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import numpy as np

EAR_DIR = Path(__file__).resolve().parents[1] / "agenti" / "percezione" / "ear"
BACKEND_DIR = Path(__file__).resolve().parents[1] / "backend"
for p in (str(EAR_DIR), str(BACKEND_DIR)):
    if p not in sys.path:
        sys.path.insert(0, p)

import deep_review
import enhance
import isolator
import speakers


def _sine(length: int, freq: float, amp: float) -> np.ndarray:
    t = np.arange(length, dtype=np.float32) / 16000.0
    return (amp * np.sin(2.0 * math.pi * freq * t)).astype(np.float32)


class EarIsolatorTests(unittest.TestCase):

    def test_validate_onnx_path_rejects_traversal_and_bad_extension(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            bad_ext = tmp_path / "model.bin"
            bad_ext.write_bytes(b"1234")
            with self.assertRaisesRegex(ValueError, "extension_invalid"):
                isolator.validate_onnx_path(bad_ext)
            with self.assertRaisesRegex(ValueError, "path_traversal"):
                isolator.validate_onnx_path(str(tmp_path / ".." / "model.onnx"))
            with self.assertRaisesRegex(ValueError, "path_invalid"):
                isolator.validate_onnx_path("model\x00.onnx")

    def test_validate_onnx_path_enforces_root_and_sha256(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            allowed = tmp_path / "allowed"
            denied = tmp_path / "denied"
            allowed.mkdir()
            denied.mkdir()
            ok_model = allowed / "base_16k.onnx"
            payload = b"onnx-test-payload"
            ok_model.write_bytes(payload)
            digest = hashlib.sha256(payload).hexdigest()

            resolved = isolator.validate_onnx_path(
                ok_model, allowed_roots=[str(allowed)], expected_sha256=digest
            )
            self.assertEqual(resolved, ok_model.resolve())

            with self.assertRaisesRegex(ValueError, "sha256_mismatch"):
                isolator.validate_onnx_path(
                    ok_model, allowed_roots=[str(allowed)], expected_sha256="0" * 64
                )

            bad_root_model = denied / "other.onnx"
            bad_root_model.write_bytes(payload)
            with self.assertRaisesRegex(ValueError, "root_denied"):
                isolator.validate_onnx_path(bad_root_model, allowed_roots=[str(allowed)])

    def test_commercial_mode_blocks_research_weights_but_allows_explicit_override(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            research = tmp_path / "research" / "base_16k"
            research.mkdir(parents=True)
            res_model = research / "model_int8.onnx"
            res_model.write_bytes(b"research-onnx")

            commercial = tmp_path / "commercial"
            commercial.mkdir()
            com_model = commercial / "custom.onnx"
            com_model.write_bytes(b"commercial-onnx")

            with mock.patch.object(isolator, "DEFAULT_ROOT", tmp_path):
                with mock.patch.dict(os.environ, {"NUXIVA_EAR_ISOLATOR_PRESET": "base_16k", "NUXIVA_COMMERCIAL": "0"}, clear=False):
                    os.environ.pop("NUXIVA_EAR_ISOLATOR_MODEL", None)
                    self.assertEqual(
                        isolator.resolve_model_path(isolator.IsolatorSettings.from_env()),
                        res_model.resolve(),
                    )
                with mock.patch.dict(os.environ, {"NUXIVA_EAR_ISOLATOR_PRESET": "base_16k", "NUXIVA_COMMERCIAL": "1"}, clear=False):
                    os.environ.pop("NUXIVA_EAR_ISOLATOR_MODEL", None)
                    self.assertIsNone(
                        isolator.resolve_model_path(isolator.IsolatorSettings.from_env())
                    )
                with mock.patch.dict(
                    os.environ,
                    {
                        "NUXIVA_EAR_ISOLATOR_PRESET": "base_16k",
                        "NUXIVA_COMMERCIAL": "1",
                        "NUXIVA_EAR_ISOLATOR_MODEL": str(com_model),
                    },
                    clear=False,
                ):
                    self.assertEqual(
                        isolator.resolve_model_path(isolator.IsolatorSettings.from_env()),
                        com_model.resolve(),
                    )

    def test_py_frontend_identity_and_far_field_gain_guard(self):
        fe = isolator._PyFrontend(100.0, 18.0, True, 2)
        delay = fe.algorithmic_delay_samples
        quiet = _sine(4800, 320.0, 0.008)
        zero = np.zeros((isolator.WB_BINS, 2), dtype=np.float32)
        out = []
        for i in range(0, len(quiet), isolator.WB_HOP):
            _, _, emit, _ = fe.analyze_hop(quiet[i:i + isolator.WB_HOP])
            out.append(fe.synthesize_hop(zero, emit))
        merged = np.concatenate(out)
        start = delay + isolator.WB_N_FFT
        err = float(np.max(np.abs(merged[start:] - quiet[start - delay:len(quiet) - delay])))
        self.assertLess(err, 1e-4)

    def test_energy_drop_guard_rescues_distant_voice(self):
        fallback = _sine(1600, 440.0, 0.06)
        suppressed = _sine(1600, 440.0, 0.001)
        rescued, triggered = isolator.apply_energy_drop_guard(suppressed, fallback, 0.18)
        self.assertTrue(triggered)
        self.assertGreater(
            float(np.sqrt(np.mean(rescued ** 2))),
            float(np.sqrt(np.mean(suppressed ** 2))) * 5.0,
        )

    def test_snr_probe_mode_and_clean_pair(self):
        with mock.patch.dict(os.environ, {"NUXIVA_EAR_ENHANCE_ENGINE": "spectral"}, clear=False):
            isolator.reset_cache()
            profile = enhance.NoiseProfile()
            loud = _sine(3200, 400.0, 0.2)
            asr_clean, probe, mode = enhance.clean_pair(loud, profile, noise_rms=0.004)
            self.assertEqual(mode, "dry")
            self.assertEqual(len(asr_clean), len(loud))
            self.assertEqual(len(probe), len(loud))

            noisy = _sine(3200, 400.0, 0.012)
            _, _, noisy_mode = enhance.clean_pair(noisy, profile, noise_rms=0.01)
            self.assertEqual(noisy_mode, "isolated")

    def test_inspect_dual_upgrades_from_secondary_probe(self):
        class StubSpeakerContext(speakers.SpeakerContext):
            def __init__(self):
                self.calls = 0

            def inspect(self, audio, alone, programme=False):
                self.calls += 1
                if self.calls == 1:
                    return None, 0.42, {"voice_verified": False, "voice_reason": "low"}, audio
                return "nunzio", 0.81, {"voice_verified": True, "voice_reason": "verified"}, audio

        ctx = StubSpeakerContext()
        a1 = _sine(1600, 300.0, 0.05)
        a2 = _sine(1600, 300.0, 0.08)
        slug, score, info, _ = ctx.inspect_dual(a1, a2, "nunzio", False)
        self.assertEqual(slug, "nunzio")
        self.assertAlmostEqual(score, 0.81, places=5)
        self.assertTrue(info["voice_verified"])

    def test_deep_review_fuses_multiple_cleaning_branches(self):
        audio = _sine(1600, 350.0, 0.05)
        branches = [
            deep_review.BranchResult("harmochrono", 1.35, audio, [{"text": "accendi la luce in cucina"}], "accendi la luce in cucina"),
            deep_review.BranchResult("spectral", 1.0, audio, [{"text": "accendi la luce in cucina"}], "accendi la luce in cucina"),
            deep_review.BranchResult("raw_hp", 0.75, audio, [{"text": "accendi luce cucina"}], "accendi luce cucina"),
        ]
        segments, _, report = deep_review.fuse_branches(branches)
        self.assertEqual(segments[0]["text"], "accendi la luce in cucina")
        self.assertEqual(report["winner"], "harmochrono")
        self.assertIn("accendi", report["consensus_text"])
        self.assertIn("cucina", report["consensus_text"])
        self.assertGreater(report["consensus_agreement"], 0.7)


if __name__ == "__main__":
    unittest.main()
