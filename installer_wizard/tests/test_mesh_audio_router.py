import os
import sys
import unittest
from pathlib import Path
from unittest import mock

BACKEND = Path(__file__).resolve().parents[1] / "backend"
if str(BACKEND) not in sys.path:
    sys.path.append(str(BACKEND))

import mesh_audio_router as router


def node(node_id, *, online=True, kind="compute", **telemetry):
    return {"id": node_id, "type": kind, "ip": f"10.0.0.{len(node_id)}", "online": online, "telemetry": telemetry}


class ScoreTests(unittest.TestCase):
    def test_offline_and_non_compute_nodes_are_excluded(self):
        self.assertEqual(router.score_compute_node(node("a", online=False)), -1.0)
        self.assertEqual(router.score_compute_node(node("a", kind="micro")), -1.0)
        self.assertEqual(router.score_compute_node({}), -1.0)

    def test_gpu_outranks_cpu_only_and_nvidia_gets_bonus(self):
        base = {"ram_total_gb": 16, "cpu_cores": 8}
        cpu = router.score_compute_node(node("a", **base))
        other = router.score_compute_node(node("b", gpu_name="AMD Radeon", **base))
        nvidia = router.score_compute_node(node("c", gpu_name="NVIDIA RTX 4090", **base))
        self.assertGreater(other, cpu)
        self.assertGreater(nvidia, other)

    def test_gpu_name_none_is_not_a_gpu(self):
        base = {"ram_total_gb": 16, "cpu_cores": 8}
        self.assertEqual(
            router.score_compute_node(node("a", gpu_name="none", **base)),
            router.score_compute_node(node("a", **base)),
        )

    def test_load_and_latency_lower_the_score_never_below_zero(self):
        idle = router.score_compute_node(node("a", ram_total_gb=8, cpu_cores=4, cpu_percent=0, ping_ms=0))
        busy = router.score_compute_node(node("a", ram_total_gb=8, cpu_cores=4, cpu_percent=90, ping_ms=200))
        starved = router.score_compute_node(node("a", ram_total_gb=0, cpu_cores=0, cpu_percent=100, ping_ms=9999))
        self.assertGreater(idle, busy)
        self.assertEqual(starved, 0.0)

    def test_boolean_and_string_telemetry_fall_back_to_defaults(self):
        dirty = router.score_compute_node(node("a", ram_total_gb=True, cpu_cores="many"))
        clean = router.score_compute_node(node("a"))
        self.assertEqual(dirty, clean)

    def test_node_type_is_case_and_space_insensitive(self):
        self.assertGreaterEqual(router.score_compute_node(node("a", kind="  Server ")), 0.0)


class SelectionTests(unittest.TestCase):
    def test_empty_or_invalid_topology_falls_back_to_localhost(self):
        for topology in ({}, {"nodes": []}, {"nodes": None}, None, {"nodes": ["x", 3]}):
            plan = router.select_best_ear_server(topology, prefer_tls=False)
            self.assertEqual(plan["target"]["node_id"], "local")
            self.assertEqual(plan["target"]["ws_url"], "ws://127.0.0.1:8080/ws/ear")
            self.assertEqual(plan["fallbacks"], [])

    def test_tls_preference_changes_primary_url_only(self):
        topology = {"nodes": [node("srv", ram_total_gb=16, cpu_cores=8)]}
        plan = router.select_best_ear_server(topology, prefer_tls=True)
        target = plan["target"]
        self.assertTrue(target["ws_url"].startswith("wss://"))
        self.assertTrue(target["ws_url_plain"].startswith("ws://"))
        self.assertTrue(target["ws_url_tls"].startswith("wss://"))

    def test_ports_follow_environment(self):
        with mock.patch.dict(os.environ, {"NUXIVA_HTTP_PORT": "9000", "NUXIVA_HTTPS_PORT": "9443"}):
            plan = router.select_best_ear_server({}, prefer_tls=False)
            self.assertTrue(plan["target"]["ws_url_plain"].endswith(":9000/ws/ear"))
            self.assertTrue(plan["target"]["ws_url_tls"].endswith(":9443/ws/ear"))

    def test_ties_break_by_node_id_and_fallbacks_capped_at_three(self):
        nodes = [node(f"n{i}", ram_total_gb=8, cpu_cores=4) for i in (5, 3, 1, 4, 2)]
        plan = router.select_best_ear_server({"nodes": nodes})
        self.assertEqual(plan["target"]["node_id"], "n1")
        self.assertEqual([f["node_id"] for f in plan["fallbacks"]], ["n2", "n3", "n4"])

    def test_stream_contract_is_stable(self):
        plan = router.select_best_ear_server({})
        self.assertEqual(
            (plan["mesh_mode"], plan["sample_rate"], plan["channels"], plan["format"]),
            ("direct_pcm_ws", 16000, 1, "pcm_s16le"),
        )


if __name__ == "__main__":
    unittest.main()
