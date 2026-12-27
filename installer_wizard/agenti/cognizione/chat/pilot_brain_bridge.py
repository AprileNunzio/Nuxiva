from dataclasses import dataclass
import json
from typing import Optional


@dataclass(frozen=True)
class BrainPilotDecision:
    mode: str
    sanitized_prompt: str
    redacted_count: int
    macro_json: Optional[str]


class PilotBrainBridge:
    def __init__(self, promotion_threshold: int = 3) -> None:
        self._threshold = max(1, promotion_threshold)
        self._distiller = None
        self._engine = None

    def _native(self):
        import nuxiva_native
        return nuxiva_native

    def _get_engine(self):
        if self._engine is None:
            self._engine = self._native().RustPilotEngine(16)
        return self._engine

    def _get_distiller(self):
        if self._distiller is None:
            self._distiller = self._native().RustMacroDistiller(self._threshold)
        return self._distiller

    def route_prompt(self, raw_prompt: str) -> BrainPilotDecision:
        native = self._native()
        sanitized, redacted = native.pilot_scrub_pii(raw_prompt)
        macro = self._get_distiller().match_promoted(sanitized)
        if macro is not None:
            return BrainPilotDecision(
                mode="reflex_macro_zero_token",
                sanitized_prompt=sanitized,
                redacted_count=redacted,
                macro_json=macro,
            )
        return BrainPilotDecision(
            mode="brain_llm_planned",
            sanitized_prompt=sanitized,
            redacted_count=redacted,
            macro_json=None,
        )

    def record_confirmed_steps(self, trigger_phrase: str, steps: list[dict]) -> str:
        distiller = self._get_distiller()
        return distiller.record_confirmed(trigger_phrase, json.dumps(steps))

    def engine_state(self) -> tuple[str, int]:
        engine = self._get_engine()
        return engine.state(), engine.actions_remaining()
