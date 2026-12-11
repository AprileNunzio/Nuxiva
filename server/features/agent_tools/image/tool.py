import logging
import os
import secrets
import time
from typing import Dict, Any, Optional
from server.config.env import settings
from server.core.scanner.base import DiscoveryManifest
from server.features.agent_tools.base import BaseAgentTool
from server.features.agent_tools.image.studio import StudioFailure, run_studio, studio_ready
from server.features.agent_tools.outcome import INTEGRATION_MISSING, not_configured

logger = logging.getLogger("nuxiva.tool.image")

ASPECTS = {"1:1", "16:9", "9:16"}


def build_image_prompt(
    visual_description: str,
    text_inscription: Optional[str],
    language: str,
    aspect_ratio: str,
    style: str,
) -> str:
    prompt = f"{visual_description}. Style: {style}, aspect ratio: {aspect_ratio}. "
    if text_inscription:
        prompt += f"Featuring visible textual typography clearly written: '{text_inscription}' (in {language} language)."
    return prompt


async def generate_image_with_text(
    visual_description: str,
    text_inscription: Optional[str] = None,
    language: Optional[str] = None,
    aspect_ratio: str = "1:1",
    style: str = "cinematic",
) -> Dict[str, Any]:
    resolved_lang = (language or getattr(settings, "NUXIVA_DEFAULT_LANGUAGE", "it") or "it").lower()
    aspect = aspect_ratio if aspect_ratio in ASPECTS else "1:1"
    prompt = build_image_prompt(visual_description, text_inscription, resolved_lang, aspect, style)
    context = {
        "prompt": prompt,
        "text_inscription": text_inscription,
        "language_used": resolved_lang,
        "aspect_ratio": aspect,
        "style": style,
    }
    endpoint = settings.NUXIVA_STUDIO_ENDPOINT
    key = settings.NUXIVA_STUDIO_KEY
    model = settings.NUXIVA_STUDIO_IMAGE_MODEL
    if not studio_ready(endpoint, key, model):
        return not_configured("generate_image", "image_generate", INTEGRATION_MISSING, **context)
    out_dir = os.path.join(os.path.abspath(settings.DATA_DIR), "generated_images")
    os.makedirs(out_dir, mode=0o700, exist_ok=True)
    job = {
        "model": model,
        "prompt": prompt,
        "size": aspect,
        "count": 1,
        "out_dir": out_dir,
        "stem": f"image_{time.time_ns()}_{secrets.token_hex(4)}",
    }
    try:
        files = await run_studio(settings.NUXIVA_STUDIO_BIN, endpoint, key, job, settings.NUXIVA_STUDIO_TIMEOUT_SECONDS)
    except StudioFailure as failure:
        logger.warning("Image generation failed: %s", failure.code)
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

class ImageTool(BaseAgentTool):
    @property
    def manifest(self) -> DiscoveryManifest:
        return DiscoveryManifest(
            id="generate_image",
            name="AI Image Generator",
            category="tool",
            description="Genera immagini con descrizioni visive e testo tipografico sovrapposto.",
            icon="🎨",
            parameters={
                "type": "object",
                "properties": {
                    "visual_description": {"type": "string"},
                    "text_inscription": {"type": "string"},
                    "aspect_ratio": {"type": "string", "default": "1:1"},
                    "style": {"type": "string", "default": "cinematic"},
                },
                "required": ["visual_description"],
            },
            metadata={"alias": "image"},
        )

    async def execute(self, visual_description: str, text_inscription: Optional[str] = None, aspect_ratio: str = "1:1", style: str = "cinematic", **kwargs: Any) -> Dict[str, Any]:
        return await generate_image_with_text(
            visual_description=visual_description,
            text_inscription=text_inscription,
            aspect_ratio=aspect_ratio,
            style=style,
        )
