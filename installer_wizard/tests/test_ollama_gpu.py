import asyncio
import unittest
from pathlib import Path

import ollama_gpu

RUN_ID = "0123456789abcdef0123456789abcdef"
CPU_LOG = 'level=INFO source=types.go:131 msg="inference compute" id=cpu library=cpu compute="" name=cpu'
GPU_LOG = 'level=INFO source=types.go:131 msg="inference compute" id=GPU-1 library=CUDA name=CUDA0 description="P100"'


def fake_sh(journal: str, smi: tuple[int, str]):
    calls = []

    async def sh(*cmd, timeout=60):
        calls.append(cmd[0])
        if cmd[0] == "systemctl":
            return 0, RUN_ID
        if cmd[0] == "journalctl":
            return 0, journal
        return smi

    return sh, calls


class TestOllamaGpu(unittest.TestCase):
    def setUp(self):
        ollama_gpu._cache.clear()

    def test_libraries_from_log(self):
        self.assertEqual(ollama_gpu.compute_libraries(CPU_LOG + "\n" + GPU_LOG), {"cpu", "cuda"})
        self.assertEqual(ollama_gpu.compute_libraries("altro"), set())

    def test_classify(self):
        self.assertEqual(ollama_gpu.classify(set(), True), "unknown")
        self.assertEqual(ollama_gpu.classify({"cuda"}, True), "gpu")
        self.assertEqual(ollama_gpu.classify({"cpu"}, True), "cpu_fallback")
        self.assertEqual(ollama_gpu.classify({"cpu"}, False), "cpu")

    def test_cpu_with_gpu_present(self):
        sh, calls = fake_sh(CPU_LOG, (0, "GPU 0: Tesla P100 (UUID: GPU-1)"))
        self.assertEqual(asyncio.run(ollama_gpu.mode(sh)), "cpu_fallback")
        asyncio.run(ollama_gpu.mode(sh))
        self.assertEqual(calls.count("journalctl"), 1)

    def test_cpu_without_gpu(self):
        sh, _ = fake_sh(CPU_LOG, (127, "nvidia-smi: not found"))
        self.assertEqual(asyncio.run(ollama_gpu.mode(sh)), "cpu")

    def test_gpu_skips_smi(self):
        sh, calls = fake_sh(GPU_LOG, (0, ""))
        self.assertEqual(asyncio.run(ollama_gpu.mode(sh)), "gpu")
        self.assertNotIn("nvidia-smi", calls)

    def test_unit_waits_for_gpu(self):
        root = Path(__file__).resolve().parents[2]
        step = (root / "scripts/os/steps/50-ollama.sh").read_text(encoding="utf-8")
        self.assertIn("After=nvidia-persistenced.service", step)
        self.assertIn("ExecStartPre=-/bin/bash $GPU_WAIT", step)
        wait = (root / "scripts/os/ollama/gpu-wait.sh").read_text(encoding="utf-8")
        self.assertIn("nvidia-smi -L", wait)


if __name__ == "__main__":
    unittest.main()
