import json
import logging
from contextlib import aclosing
from typing import AsyncGenerator

import httpx

from server.config.env import settings
from server.core.orchestrator.brain_routing import brain_order_for, keep_alive_for
from server.features.llm_gateway.contracts import LLMRequest
from server.features.llm_gateway.supervisor_bridge import is_remote_ref
from server.features.llm_gateway.tuning import apply as apply_tuning
from server.features.cpu_engine import client as cpu_client
from server.features.cpu_engine.selector import selector as cpu_selector

logger = logging.getLogger("nuxiva.llm_gateway.stream")


class StreamUnavailable(RuntimeError):
    pass


def chain_for(request: LLMRequest) -> list[str]:
    return [m for m in request.models if m] or brain_order_for(request.component) or [settings.NUXIVA_LLM_MODEL or request.model_name]


def messages_for(request: LLMRequest) -> list[dict]:
    messages = [{"role": m.role, "content": m.content} for m in request.messages]
    if request.system_prompt:
        messages.insert(0, {"role": "system", "content": request.system_prompt})
    return messages


def payload_for(model: str, request: LLMRequest, chain: list[str]) -> dict:
    return {"model": model, "messages": messages_for(request), "stream": True,
            "keep_alive": keep_alive_for(model, "24h" if model == (request.pinned or chain[0]) else "5m"),
            "options": {"temperature": request.temperature, "num_predict": request.max_tokens}}


async def ollama_chunks(base_url: str, payload: dict) -> AsyncGenerator[str, None]:
    async with httpx.AsyncClient(timeout=httpx.Timeout(180.0, connect=10.0)) as client:
        async with client.stream("POST", f"{base_url}/api/chat", json=payload) as response:
            response.raise_for_status()
            async for line in response.aiter_lines():
                if not line.strip():
                    continue
                data = json.loads(line)
                if data.get("error"):
                    raise StreamUnavailable(str(data["error"]))
                piece = (data.get("message") or {}).get("content") or ""
                if piece:
                    yield piece
                if data.get("done"):
                    return


async def stream(gateway, request: LLMRequest) -> AsyncGenerator[str, None]:
    request = apply_tuning(request)
    chain = await cpu_selector.prefer(chain_for(request), settings.NUXIVA_LLM_MODEL)
    target_url = gateway.get_ollama_url()
    errors = []
    for model in chain:
        if is_remote_ref(model):
            continue
        started = False
        is_cpu = cpu_client.is_cpu_ref(model)
        try:
            logger.info("Routing LLM request to base_url: %s for model: %s", target_url, model)
            source = (cpu_client.chunks(settings.CPU_ENGINE_URL, messages_for(request), request.temperature, request.max_tokens)
                      if is_cpu else ollama_chunks(target_url, payload_for(model, request, chain)))
            async with aclosing(source) as chunks:
                async for piece in chunks:
                    started = True
                    gateway.last_stream_model = model if is_cpu else f"ollama/{model}"
                    yield piece
            if started:
                return
        except (httpx.HTTPError, ValueError, StreamUnavailable, cpu_client.EngineUnavailable) as exc:
            if is_cpu:
                cpu_selector.reset()
            if started:
                raise
            errors.append(f"{model}: {exc}")
            logger.warning("Streaming non disponibile con %s: %s", model, exc)
    response = await gateway.generate_completion(request)
    if response.is_synthetic:
        raise StreamUnavailable("; ".join(errors) or "nessun modello linguistico disponibile")
    gateway.last_stream_model = response.model_used
    yield response.content
