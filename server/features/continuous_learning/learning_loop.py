import logging
from typing import Any

from server.core.agent_registry.interfaces import AgentTaskResponse
from server.core.orchestrator.skill_acquisition import acquire_missing_skill

logger = logging.getLogger("nuxiva.continuous_learning")


class ContinuousLearningEngine:
    def __init__(self) -> None:
        self.is_learning: bool = False
        self.max_repair_attempts: int = 3

    def failure_shape(self, failure_reason: str) -> str:
        native = getattr(self._native(), "incident_mask", None)
        text = str(failure_reason)[:16384]
        if native is not None:
            return native(text)
        return " ".join("#" if any(c.isdigit() for c in w) else w.lower() for w in text.split()[:40])[:240]

    @staticmethod
    def _native():
        try:
            import nuxiva_native
        except ImportError:
            return None
        return nuxiva_native

    async def handle_failure(
        self,
        task_query: str,
        failure_reason: str,
        orchestrator_ref: Any = None,
        task_id: str = "self_heal",
        intent: str = "dynamic_recovery",
        device_id: str = "local_node",
    ) -> AgentTaskResponse:
        self.is_learning = True
        shape = self.failure_shape(failure_reason)
        enriched_goal = f"{task_query} [failure_shape={shape}]"
        response = await acquire_missing_skill(
            task_id=task_id,
            intent=intent,
            query=enriched_goal,
            device_id=device_id,
        )
        self.is_learning = False
        return response


learning_engine = ContinuousLearningEngine()
