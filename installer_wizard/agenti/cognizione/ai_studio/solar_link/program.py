import json
import ssl
import subprocess
from http.client import HTTPException, HTTPSConnection
from pathlib import Path

MANIFEST = Path(__file__).with_name("program.json")
SYSTEMCTL_TIMEOUT_S = 3
HEALTH_TIMEOUT_S = 3
STATES = frozenset({"active", "inactive", "failed", "activating", "deactivating"})


def manifest() -> dict:
    value = json.loads(MANIFEST.read_text(encoding="utf-8"))
    required = {"id", "kind", "name", "port", "protocol", "unit", "permissions", "update"}
    if not required <= value.keys() or value["protocol"] != "https":
        raise ValueError("solar_program_manifest_invalid")
    return value


def unit_state(unit: str) -> str:
    try:
        done = subprocess.run(["systemctl", "is-active", unit], capture_output=True, text=True, timeout=SYSTEMCTL_TIMEOUT_S, check=False)
    except (OSError, subprocess.TimeoutExpired):
        return "unknown"
    state = done.stdout.strip()
    return state if state in STATES else "unknown"


def health(host: str, port: int, context: ssl.SSLContext) -> dict | None:
    connection = HTTPSConnection(host, port, timeout=HEALTH_TIMEOUT_S, context=context)
    try:
        connection.request("GET", "/health")
        reply = connection.getresponse()
        return json.loads(reply.read(512)) if reply.status == 200 else None
    except (OSError, ssl.SSLError, HTTPException, ValueError):
        return None
    finally:
        connection.close()


def describe(host: str, context: ssl.SSLContext) -> dict:
    spec = manifest()
    reply = health(host, spec["port"], context)
    return {
        "manifest": spec,
        "state": unit_state(spec["unit"]),
        "reachable": reply is not None,
        "version": reply.get("version") if reply else None,
        "actions": {"start": False, "stop": False, "update": False, "uninstall": False},
    }
