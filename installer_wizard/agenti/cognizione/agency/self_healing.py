import json
import time
from dataclasses import dataclass

from agenti.agency import incidents


@dataclass
class ToolHealthIncident:
    incident_id: str
    fingerprint: str
    tool_name: str
    error_trace: str
    detected_at: float
    shape: str
    decision: str
    occurrences: int
    patch_status: str
    proposed_patch: str | None = None
    applied_hotpatch: str | None = None
    verification_passed: bool = False


class AutonomousSelfHealingGovernor:
    def __init__(self) -> None:
        self.incidents: list[ToolHealthIncident] = []
        self.active_hotpatches: dict[str, dict] = {}
        self._desk = incidents.new_desk()

    def diagnose_failure(
        self,
        tool_name: str,
        error_message: str,
        raw_trace: str = "",
        retryable: bool = True,
    ) -> dict:
        text = f"{error_message}\n{raw_trace}".strip()
        source = incidents.source_name(f"tool:{tool_name}")
        day = int(time.time() // 86400)
        observation = json.loads(self._desk.record(source, text, day))
        decision = self._desk.decide(observation["fingerprint"], retryable)
        incident = ToolHealthIncident(
            incident_id=f"inc_{int(time.time() * 1000)}_{len(self.incidents)}",
            fingerprint=observation["fingerprint"],
            tool_name=tool_name,
            error_trace=error_message[:400],
            detected_at=time.time(),
            shape=incidents.mask(text),
            decision=decision,
            occurrences=observation["count"],
            patch_status="diagnosed",
        )
        self.incidents.append(incident)
        return {
            "incident_id": incident.incident_id,
            "tool_name": tool_name,
            "fingerprint": incident.fingerprint,
            "root_cause": incident.shape,
            "occurrences": incident.occurrences,
            "decision": decision,
            "auto_repair_viable": decision == "retry",
        }

    def synthesize_and_apply_patch(
        self,
        incident_id: str,
        adapter_code_snippet: str | None = None,
        verified: bool = False,
    ) -> dict:
        incident = next((i for i in self.incidents if i.incident_id == incident_id), None)
        if incident is None:
            return {"status": "incident_not_found"}
        if not adapter_code_snippet:
            return {"status": "no_patch_proposed", "incident_id": incident_id, "decision": incident.decision}
        incident.proposed_patch = adapter_code_snippet
        if not verified:
            incident.patch_status = "proposed_unverified"
            return {
                "status": "proposed",
                "incident_id": incident_id,
                "tool_name": incident.tool_name,
                "verification": "not_run",
                "hotpatch_active": False,
            }
        incident.applied_hotpatch = adapter_code_snippet
        incident.verification_passed = True
        incident.patch_status = "hotpatch_active_in_registry"
        self._desk.recovered(incident.fingerprint)
        self.active_hotpatches[incident.tool_name] = {
            "incident_id": incident_id,
            "applied_at": time.time(),
            "root_cause": incident.shape,
            "patch_code": adapter_code_snippet,
            "status": "operational",
        }
        return {
            "status": "repaired",
            "incident_id": incident_id,
            "tool_name": incident.tool_name,
            "verification": "passed",
            "hotpatch_active": True,
        }

    def tool_status(self, tool_name: str) -> dict:
        patch = self.active_hotpatches.get(tool_name)
        if patch:
            return {
                "tool_name": tool_name,
                "status": "healthy_self_healed",
                "active_patch": patch,
            }
        open_for_tool = [
            i for i in self.incidents if i.tool_name == tool_name and not i.verification_passed
        ]
        if open_for_tool:
            latest = open_for_tool[-1]
            return {
                "tool_name": tool_name,
                "status": "degraded_open_incident",
                "active_patch": None,
                "occurrences": latest.occurrences,
                "decision": latest.decision,
            }
        return {
            "tool_name": tool_name,
            "status": "healthy_nominal",
            "active_patch": None,
        }


healing_governor = AutonomousSelfHealingGovernor()
