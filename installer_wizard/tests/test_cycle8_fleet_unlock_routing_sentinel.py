import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import MagicMock, patch

from starlette.requests import Request

ROOT = Path(__file__).resolve().parents[1]
for extra in (ROOT, ROOT / "backend", ROOT / "agenti"):
    if str(extra) not in sys.path:
        sys.path.insert(0, str(extra))

import snapshot
from agenti.agency import blueprint, commands as agency_commands, deliverables, office, service as agency_service
from agenti.desktop import display_scope
from agenti.sentinel import memory as sentinel_memory
from agenti.sentinel import memory_vault


def _make_req(ip: str = "192.168.86.10", scheme: str = "https", headers: dict | None = None) -> Request:
    raw = [(b"host", b"192.168.86.142")]
    for k, v in (headers or {}).items():
        raw.append((k.lower().encode(), v.encode()))
    return Request({
        "type": "http",
        "method": "GET",
        "scheme": scheme,
        "path": "/api/state",
        "query_string": b"",
        "headers": raw,
        "client": (ip, 50000),
    })


class Cycle8Tests(unittest.TestCase):
    def test_team_assignees_maps_robotics_to_real_fleet_ids(self):
        bp = blueprint.parse({
            "title": "Armatura Robotica",
            "summary": "Esoscheletro controllato da microcontrollore",
            "architecture": "CAD 3D + firmware ESP32",
            "roles": [{"id": "cad", "mission": "stampa 3d"}, {"id": "firmware", "mission": "esp32"}],
            "tasks": [{"id": f"t{i}", "title": f"Task {i}", "role": "cad"} for i in range(6)],
        }, "Costruisci una armatura robotica con arduino e sensori")
        assigned = agency_service._team_assignees(bp, {}, goal="Costruisci una armatura robotica con arduino e sensori")
        self.assertIn("esperto-robotics-maker", assigned)
        self.assertIn("esperto-embedded-firmware", assigned)
        self.assertIn("esperto-project-manager", assigned)
        self.assertTrue(all(a.startswith("esperto-") for a in assigned))

    def test_https_admin_unlocks_page80_on_private_lan_only(self):
        req_https = _make_req(scheme="https")
        req_http = _make_req(scheme="http")
        req_proxy = _make_req(scheme="https", headers={"X-Forwarded-For": "8.8.8.8"})
        with patch.dict(os.environ, {"NUXIVA_KIOSK": "1", "NUXIVA_REMOTE_KIOSK": "0"}), \
                patch.object(display_scope, "is_host_display", return_value=False), \
                patch.object(display_scope, "is_remote_kiosk_active", return_value=False), \
                patch.object(display_scope, "gate_enabled", return_value=True), \
                patch.object(display_scope, "session_user", return_value="nuxiva"), \
                patch.object(display_scope, "account", return_value={"role": "owner"}), \
                patch.object(display_scope, "allows", return_value=True):
            self.assertEqual(display_scope.remote_display_scope(req_https), "signed_in")
            self.assertTrue(display_scope.remote_display_scope(req_http))
            self.assertTrue(display_scope.remote_display_scope(req_proxy))

    def test_signed_in_snapshot_uses_recognized_audience(self):
        snapshot._shared.clear()
        with patch.object(snapshot, "full_snapshot", return_value={"ok": True}) as build:
            snapshot.shared_snapshot(False, remote="signed_in")
        self.assertEqual(build.call_args.kwargs, {"recognized": True})

    def test_agency_claims_mostrami_tutti_i_progetti(self):
        self.assertTrue(agency_commands.recognizes("Mostrami tutti i progetti"))
        self.assertTrue(agency_commands.recognizes("mostra i miei progetti"))
        self.assertFalse(agency_commands.recognizes("Mostrami un motore V8"))

    def test_sentinel_memory_quarantines_broken_chain_and_recovers(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            mem = sentinel_memory.Memory()
            mem.swept_at = 9_999_999_999.0
            fake_engine = MagicMock()
            fake_engine.new_day_key.return_value = b"k" * 32
            fake_engine.verify.side_effect = ValueError("memory.chain.broken: 951")
            fake_engine.seal.return_value = (b"FRAME1", "head-abc")
            mem.engine = fake_engine
            with patch("agenti.sentinel.vault.root", return_value=root):
                day = sentinel_memory.day_of(1_700_000_000)
                broken_file = memory_vault.day_path(day)
                broken_file.write_bytes(b"corrupted-chain-bytes")
                sid = mem.add({"id": "s1", "start_ms": 1_700_000_000_000})
                self.assertEqual(sid, "s1")
                self.assertEqual(broken_file.read_bytes(), b"FRAME1")
                quarantined = list((root / "memory" / "days").glob(f"{day}.broken.*"))
                self.assertEqual(len(quarantined), 1)
                self.assertEqual(quarantined[0].read_bytes(), b"corrupted-chain-bytes")

    def test_kanban_hides_approve_on_autonomous_done_and_running_tasks(self):
        kb = office._build_kanban([
            {"id": "t_done", "title": "Completato", "role": "backend", "status": "done", "attempts": 1},
            {"id": "t_run", "title": "In corso", "role": "frontend", "status": "running", "attempts": 1},
            {"id": "t_rev", "title": "Critico", "role": "security", "status": "review", "attempts": 1},
        ], [])
        self.assertEqual(kb["to_watch"][0]["actions"], [])
        self.assertNotIn("approve", kb["in_progress"][0]["actions"])
        self.assertIn("approve", kb["to_approve"][0]["actions"])

    def test_deliverables_catalog_and_preview_categorize_all_artifact_kinds(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            proj = root / "demo"
            (proj / "static").mkdir(parents=True)
            (proj / "PIANO.md").write_text("# Piano\nSpiegazione tecnica", encoding="utf-8")
            (proj / "render.png").write_bytes(b"\x89PNG\r\n\x1a\n")
            (proj / "model.glb").write_bytes(b"glTF")
            (proj / "static" / "index.html").write_text("<html><body>Shop</body></html>", encoding="utf-8")
            (proj / "server.py").write_text("print('ok')\n", encoding="utf-8")
            with patch("agenti.agency.workspace.root", return_value=root):
                cat = deliverables.catalog("demo")
                self.assertEqual(cat["counts"]["total"], 5)
                self.assertEqual(cat["counts"]["document"], 1)
                self.assertEqual(cat["counts"]["image"], 1)
                self.assertEqual(cat["counts"]["model3d"], 1)
                self.assertEqual(cat["counts"]["web"], 1)
                self.assertEqual(cat["counts"]["code"], 1)
                prev = deliverables.read_preview("demo", "PIANO.md")
                self.assertIn("Spiegazione tecnica", prev["text"])
                with self.assertRaises(Exception):
                    deliverables.resolve("demo", "../etc/passwd")


if __name__ == "__main__":
    unittest.main()
