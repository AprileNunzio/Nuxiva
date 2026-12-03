import asyncio
import json
import os
import tempfile
import unittest
from unittest.mock import AsyncMock, patch

from server.features.cpu_engine import client, policy, signals
from server.features.llm_gateway import gateway as gateway_module
from server.features.llm_gateway.contracts import LLMMessage, LLMRequest
from server.features.cpu_engine.selector import EngineSelector

FLAGS_512 = "flags : fpu avx2 fma bmi2 avx512f avx512bw avx512vl avx512_vnni avx512_vbmi"
FLAGS_2 = "flags : fpu avx2 fma bmi2"
FLAGS_OLD = "flags : fpu sse4_2"


def sig(gpu=False, simd="avx512", ram=16000):
    return signals.Signals(gpu=gpu, simd=simd, ram_mib=ram, cores=8)


def pick(s, measurement=None, installed=True, mode="auto"):
    return policy.decide(s, measurement, installed, mode, 7600, 1.1)


class SignalsTest(unittest.TestCase):
    def test_tiers(self):
        self.assertEqual(signals.simd_tier(signals.read_flags(FLAGS_512)), "avx512")
        self.assertEqual(signals.simd_tier(signals.read_flags(FLAGS_2)), "avx2")
        self.assertEqual(signals.simd_tier(signals.read_flags(FLAGS_OLD)), "none")
        self.assertEqual(signals.simd_tier(signals.read_flags("")), "none")

    def test_ram(self):
        self.assertEqual(signals.read_ram_mib("MemTotal:       16384000 kB\n"), 16000)
        self.assertEqual(signals.read_ram_mib("garbage"), 0)

    def test_gpu_directory(self):
        with tempfile.TemporaryDirectory() as root:
            self.assertFalse(signals.has_gpu(root))
            os.mkdir(os.path.join(root, "0000:01:00.0"))
            self.assertTrue(signals.has_gpu(root))
        self.assertFalse(signals.has_gpu("/nonexistent/path"))


class PolicyTest(unittest.TestCase):
    def test_gpu_always_ollama(self):
        self.assertEqual(pick(sig(gpu=True)).engine, policy.OLLAMA)
        self.assertEqual(pick(sig(gpu=True), policy.Measurement(50, 1)).engine, policy.OLLAMA)

    def test_cpu_only_avx512_default(self):
        self.assertEqual(pick(sig()), policy.Decision(policy.CPU_ENGINE, "avx512_default"))

    def test_avx2_needs_measurement(self):
        self.assertEqual(pick(sig(simd="avx2")).engine, policy.OLLAMA)
        self.assertEqual(pick(sig(simd="avx2"), policy.Measurement(6, 4)).engine, policy.CPU_ENGINE)

    def test_measurement_overrides_default(self):
        self.assertEqual(pick(sig(), policy.Measurement(4, 4)).reason, "measured_slower")
        self.assertEqual(pick(sig(), policy.Measurement(4.3, 4)).engine, policy.OLLAMA)
        self.assertEqual(pick(sig(), policy.Measurement(4.5, 4)).engine, policy.CPU_ENGINE)

    def test_guards(self):
        self.assertEqual(pick(sig(), installed=False).reason, "not_installed")
        self.assertEqual(pick(sig(simd="none")).reason, "no_simd")
        self.assertEqual(pick(sig(ram=4000)).reason, "low_memory")
        self.assertEqual(pick(sig(), mode="off").reason, "disabled")
        self.assertEqual(pick(sig(gpu=True), mode="force").engine, policy.CPU_ENGINE)
        self.assertEqual(pick(sig(), installed=False, mode="force").engine, policy.OLLAMA)

    def test_measurement_file(self):
        with tempfile.TemporaryDirectory() as root:
            path = os.path.join(root, "bench.json")
            self.assertIsNone(policy.load_measurement(path))
            with open(path, "w", encoding="utf-8") as handle:
                json.dump({"engine_tps": 5.5, "baseline_tps": 4.5}, handle)
            self.assertEqual(policy.load_measurement(path), policy.Measurement(5.5, 4.5))
            with open(path, "w", encoding="utf-8") as handle:
                json.dump({"engine_tps": -1, "baseline_tps": 4.5}, handle)
            self.assertIsNone(policy.load_measurement(path))
            with open(path, "w", encoding="utf-8") as handle:
                handle.write("not json")
            self.assertIsNone(policy.load_measurement(path))


class ClientTest(unittest.TestCase):
    def test_loopback_only(self):
        self.assertEqual(client.loopback_url("http://127.0.0.1:18081/x"), "http://127.0.0.1:18081")
        self.assertEqual(client.loopback_url("http://localhost:18081"), "http://localhost:18081")
        self.assertEqual(client.loopback_url("http://[::1]:18081"), "http://[::1]:18081")
        for bad in ("http://10.0.0.5:18081", "https://127.0.0.1:18081", "http://127.0.0.1", "http://evil.example:18081", ""):
            with self.assertRaises(client.EngineUnavailable):
                client.loopback_url(bad)

    def test_ref(self):
        self.assertTrue(client.is_cpu_ref(client.CPU_REF))
        self.assertFalse(client.is_cpu_ref("qwen2.5:7b"))

    def test_unhealthy_when_remote(self):
        self.assertFalse(asyncio.run(client.healthy("http://10.0.0.5:18081")))


class SelectorTest(unittest.TestCase):
    def selector_with(self, engine):
        selector = EngineSelector()
        selector.decision = AsyncMock(return_value=policy.Decision(engine, "test"))
        return selector

    def test_inserts_before_chat_model(self):
        selector = self.selector_with(policy.CPU_ENGINE)
        chain = asyncio.run(selector.prefer(["a", "chat", "b"], "chat"))
        self.assertEqual(chain, ["a", client.CPU_REF, "chat", "b"])

    def test_untouched_cases(self):
        on = self.selector_with(policy.CPU_ENGINE)
        off = self.selector_with(policy.OLLAMA)
        self.assertEqual(asyncio.run(off.prefer(["chat"], "chat")), ["chat"])
        self.assertEqual(asyncio.run(on.prefer(["other"], "chat")), ["other"])
        self.assertEqual(asyncio.run(on.prefer(["chat"], "")), ["chat"])
        already = [client.CPU_REF, "chat"]
        self.assertEqual(asyncio.run(on.prefer(already, "chat")), already)

    def test_decision_cached(self):
        selector = EngineSelector()
        with patch("server.features.cpu_engine.selector.healthy", new=AsyncMock(return_value=False)) as probe:
            asyncio.run(selector.decision())
            asyncio.run(selector.decision())
            self.assertEqual(probe.await_count, 0)
        selector.reset()
        with patch("server.features.cpu_engine.selector.healthy", new=AsyncMock(return_value=False)):
            self.assertEqual(asyncio.run(selector.decision()).engine, policy.OLLAMA)


class FakeResponse:
    def raise_for_status(self):
        return None

    def json(self):
        return {"message": {"content": "dall'ollama"}, "eval_count": 3}


class FakeHttp:
    def __init__(self, *args, **kwargs):
        pass

    async def __aenter__(self):
        return self

    async def __aexit__(self, *args):
        return False

    async def post(self, url, json=None):
        return FakeResponse()


class GatewayRoutingTest(unittest.TestCase):
    def run_gateway(self, complete):
        request = LLMRequest(model_name="chat", messages=[LLMMessage(role="user", content="ciao")], models=["chat"])
        gateway = gateway_module.LLMGateway()
        chain = AsyncMock(return_value=[client.CPU_REF, "chat"])
        with patch.object(gateway_module.cpu_selector, "prefer", new=chain), \
                patch.object(gateway_module.cpu_client, "complete", new=complete), \
                patch.object(gateway_module.httpx, "AsyncClient", new=FakeHttp), \
                patch.object(gateway_module.settings, "NUXIVA_LLM_MODEL", "chat"):
            return asyncio.run(gateway._call_ollama(request, 0.0))

    def test_engine_answers(self):
        reply = self.run_gateway(AsyncMock(return_value=("dal motore", 5)))
        self.assertEqual(reply.model_used, client.CPU_REF)
        self.assertEqual(reply.content, "dal motore")

    def test_engine_failure_falls_back(self):
        reply = self.run_gateway(AsyncMock(side_effect=client.EngineUnavailable("down")))
        self.assertEqual(reply.model_used, "ollama/chat")
        self.assertEqual(reply.content, "dall'ollama")


if __name__ == "__main__":
    unittest.main()
