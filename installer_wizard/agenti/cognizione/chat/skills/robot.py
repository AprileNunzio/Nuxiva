from __future__ import annotations

from mesh_provisioner import MeshStateLedger
from robot_orchestrator import RobotTaskError, SafetyViolation, dispatch_robot_task


def robot_skill(text: str) -> tuple[str, dict]:
    """Resolve a named robot node (e.g. 'Ferro Vecchio') and orchestrate a safe task."""
    ledger = MeshStateLedger()
    nodes = ledger.node_registry_state()
    lower = text.lower()
    target = None
    for node_id, node in nodes.items():
        if not isinstance(node, dict):
            continue
        names = [node.get("display_name") or "", node_id, *(node.get("aliases") or [])]
        if any(n and n.lower() in lower for n in names):
            target = node.get("display_name") or node_id
            break
    if not target:
        return (
            "Non ho trovato nessun nodo robot corrispondente nella rete mesh. Controlla il nome in Pannello di Controllo > Rete.",
            {"mode": "face"},
        )
    try:
        plan = dispatch_robot_task(target, text, ledger=ledger)
    except (RobotTaskError, SafetyViolation) as exc:
        return (
            f"Non posso inviare il compito a {target}: {exc}.",
            {"mode": "focus", "kind": "robot", "error": str(exc)},
        )
    steps = len(plan.get("steps") or [])
    return (
        f"Ho preparato il piano di sicurezza in {steps} fasi per {target}. Conferma o monitora dalla console del nodo.",
        {"mode": "focus", "kind": "robot", "plan": plan},
    )
