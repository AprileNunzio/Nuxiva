import logging
import os
import re
import secrets
import time
from typing import Any, Dict

from server.config.env import settings
from server.core.scanner.base import DiscoveryManifest
from server.features.agent_tools.base import BaseAgentTool
from server.features.agent_tools.image.studio import StudioFailure, run_studio, studio_ready
from server.features.agent_tools.outcome import INTEGRATION_MISSING, not_configured

logger = logging.getLogger("nuxiva.tool.speech")

FORMATS = {"wav", "mp3", "flac"}
VOICE = re.compile(r"^[A-Za-z0-9._-]{1,64}$")
MAX_TEXT = 4000


async def synthesize_speech(text: str, voice: str = "", audio_format: str = "wav") -> Dict[str, Any]:
    cleaned = " ".join(str(text or "").split())
    if not cleaned:
        return {"status": "error", "performed": False, "reason": "speech.empty_text"}
    chosen = voice.strip() or settings.NUXIVA_STUDIO_SPEECH_VOICE
    kind = audio_format if audio_format in FORMATS else "wav"
    context = {"voice": chosen, "format": kind, "characters": min(len(cleaned), MAX_TEXT)}
    if not VOICE.match(chosen):
        return {**context, "status": "error", "performed": False, "reason": "speech.invalid_voice"}
    endpoint = settings.NUXIVA_STUDIO_ENDPOINT
    key = settings.NUXIVA_STUDIO_KEY
    model = settings.NUXIVA_STUDIO_SPEECH_MODEL
    if not studio_ready(endpoint, key, model):
        return not_configured("synthesize_speech", "speech_generate", INTEGRATION_MISSING, **context)
    out_dir = os.path.join(os.path.abspath(settings.DATA_DIR), "generated_audio")
    os.makedirs(out_dir, mode=0o700, exist_ok=True)
    job = {
        "kind": "speech",
        "model": model,
        "voice": chosen,
        "text": cleaned[:MAX_TEXT],
        "format": kind,
        "out_dir": out_dir,
        "stem": f"voice_{time.time_ns()}_{secrets.token_hex(4)}",
    }
    try:
        files = await run_studio(settings.NUXIVA_STUDIO_BIN, endpoint, key, job, settings.NUXIVA_STUDIO_TIMEOUT_SECONDS)
    except StudioFailure as failure:
        logger.warning("Speech synthesis failed: %s", failure.code)
        return {**context, "status": "error", "performed": False, "reason": failure.code}
    first = files[0]
    return {
        **context,
        "status": "success",
        "performed": True,
        "filename": os.path.basename(first["path"]),
        "filepath": first["path"],
        "mime": first["mime"],
        "bytes": first["bytes"],
        "model": model,
        "created_at": time.time(),
    }


class SpeechTool(BaseAgentTool):
    @property
    def manifest(self) -> DiscoveryManifest:
        return DiscoveryManifest(
            id="synthesize_speech",
            name="Voice Synthesizer",
            category="tool",
            description="Trasforma un testo in audio parlato con il motore vocale locale.",
            icon="🔊",
            parameters={
                "type": "object",
                "properties": {
                    "text": {"type": "string"},
                    "voice": {"type": "string"},
                    "audio_format": {"type": "string", "default": "wav"},
                },
                "required": ["text"],
            },
            metadata={"alias": "speech"},
        )

    async def execute(self, text: str, voice: str = "", audio_format: str = "wav", **kwargs: Any) -> Dict[str, Any]:
        return await synthesize_speech(text, voice, audio_format)
