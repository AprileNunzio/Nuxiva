from __future__ import annotations

import json
import sys
import urllib.request
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional

_BACKEND = Path(__file__).resolve().parents[2] / "installer_wizard" / "backend"
if str(_BACKEND) not in sys.path:
    sys.path.insert(0, str(_BACKEND))

from mesh_sync import sign_envelope  # noqa: E402
from node_vitals import scan_node_vitals  # noqa: E402
from node_peripherals import scan_node_peripherals  # noqa: E402
from peripheral_runtime import apply_peripheral_runtime  # noqa: E402


def build_heartbeat_envelope(
    node_id: str,
    signing_key: bytes,
    *,
    ledger_entries: Optional[List[Dict[str, Any]]] = None,
    sys_root: Optional[Path] = None,
    dev_root: Optional[Path] = None,
) -> Dict[str, Any]:
    """Scan local edge peripherals and return a signed P2P heartbeat envelope."""
    scan = scan_node_peripherals(node_id, sys_root=sys_root, dev_root=dev_root)
    payload = {
        "node_id": node_id,
        "peripherals_scan": scan,
        "vitals": scan_node_vitals(sys_root),
        "ledger_entries": list(ledger_entries or []),
    }
    return sign_envelope(payload, signing_key)


def sync_once(
    brain_url: str,
    node_id: str,
    signing_key: bytes,
    verify_key_hex: str,
    *,
    auth_token: str = "",
    sender: Optional[Callable[[str, Dict[str, Any], Dict[str, str]], Dict[str, Any]]] = None,
    state_dir: Optional[Path] = None,
    dry_run: bool = False,
) -> Dict[str, Any]:
    """Send one signed heartbeat to the Brain and apply any queued remote peripheral configs."""
    envelope = build_heartbeat_envelope(node_id, signing_key)
    endpoint = f"{brain_url.rstrip('/')}/api/v5/mesh/sync/heartbeat"
    body = {"envelope": envelope, "verify_key_hex": verify_key_hex}
    headers = {"Content-Type": "application/json"}
    if auth_token:
        headers["Authorization"] = f"Bearer {auth_token}"

    if sender is not None:
        resp = sender(endpoint, body, headers)
    else:
        req = urllib.request.Request(
            endpoint,
            data=json.dumps(body).encode("utf-8"),
            headers=headers,
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=8) as res:
            resp = json.loads(res.read().decode("utf-8"))

    applied: List[Dict[str, Any]] = []
    for cfg in resp.get("pending_configs") or []:
        if not isinstance(cfg, dict):
            continue
        applied.append(
            apply_peripheral_runtime(
                str(cfg.get("peripheral_id") or ""),
                str(cfg.get("kind") or ""),
                cfg.get("values") if isinstance(cfg.get("values"), dict) else {},
                state_dir=state_dir,
                dry_run=dry_run,
            )
        )
    return {"ok": bool(resp.get("ok", True)), "applied_configs": applied, "response": resp}
