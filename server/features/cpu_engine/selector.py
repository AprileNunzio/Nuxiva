import time
from pathlib import Path

from server.config.env import settings
from server.features.cpu_engine import policy, signals
from server.features.cpu_engine.client import CPU_REF, healthy

TTL_SECONDS = 30.0


class EngineSelector:
    def __init__(self) -> None:
        self._stamp = 0.0
        self._decision = policy.Decision(policy.OLLAMA, "unknown")

    async def decision(self) -> policy.Decision:
        now = time.monotonic()
        if now - self._stamp < TTL_SECONDS:
            return self._decision
        installed = Path(settings.CPU_ENGINE_MARKER_PATH).is_file() and await healthy(settings.CPU_ENGINE_URL)
        self._decision = policy.decide(
            signals.collect(),
            policy.load_measurement(settings.CPU_ENGINE_BENCH_PATH),
            installed,
            settings.CPU_ENGINE_MODE,
            settings.CPU_ENGINE_MIN_RAM_MIB,
            settings.CPU_ENGINE_MIN_SPEEDUP,
        )
        self._stamp = now
        return self._decision

    async def prefer(self, chain: list[str], chat_model: str) -> list[str]:
        if not chat_model or chat_model not in chain or CPU_REF in chain:
            return chain
        if (await self.decision()).engine != policy.CPU_ENGINE:
            return chain
        index = chain.index(chat_model)
        return [*chain[:index], CPU_REF, *chain[index:]]

    def reset(self) -> None:
        self._stamp = 0.0


selector = EngineSelector()
