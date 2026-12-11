import logging
from typing import Any, Dict, Optional

from server.config.env import settings
from server.core.scanner.base import DiscoveryManifest
from server.features.agent_tools.base import BaseAgentTool
from server.features.agent_tools.render_3d.runner import RenderFailure, failure_result, render_scene
from server.features.sandbox.application.gateway import SandboxGateway
from server.features.sandbox.infrastructure.broker_client import BrokerClient

logger = logging.getLogger("nuxiva.tool.render_3d")

SCENE_SCHEMA = {
    "type": "object",
    "description": (
        "Scena dichiarativa: render {width, height, samples, output: still|frames|video, frame_start, frame_end, fps}, "
        "camera {location, target, lens_mm}, world {color, strength}, objects [{name, shape: cube|sphere|cylinder|cone|torus|plane, "
        "location, rotation_deg, scale, material {color, metallic, roughness, emission}, keyframes [{frame, location, rotation_deg, scale}]}], "
        "lights [{kind: point|sun|spot|area, location, rotation_deg, color, energy}]. Colori tra 0 e 1."
    ),
}


def default_gateway() -> SandboxGateway:
    return SandboxGateway(BrokerClient(settings.SANDBOX_SOCKET_PATH, lambda: settings.NUXIVA_SECRET_KEY))


async def render_3d_scene(scene: Dict[str, Any], gateway: Optional[SandboxGateway] = None) -> Dict[str, Any]:
    if not isinstance(scene, dict):
        return failure_result("render.scene_not_object")
    try:
        result = await render_scene(
            settings.NUXIVA_BLENDER_PLAN_BIN, gateway or default_gateway(), settings.DATA_DIR, scene
        )
    except RenderFailure as failure:
        logger.warning("3D render failed: %s", failure.code)
        return failure_result(failure.code, scene)
    return {"status": "success", "performed": True, **result}


class Render3dTool(BaseAgentTool):
    @property
    def manifest(self) -> DiscoveryManifest:
        return DiscoveryManifest(
            id="render_3d",
            name="Blender 3D Render",
            category="tool",
            description="Renderizza con Blender, nella sandbox senza rete, una scena 3D descritta in JSON: immagine, fotogrammi o video MP4.",
            icon="🎬",
            parameters={
                "type": "object",
                "properties": {"scene": SCENE_SCHEMA},
                "required": ["scene"],
            },
            metadata={"alias": "blender"},
        )

    async def execute(self, scene: Dict[str, Any], **kwargs: Any) -> Dict[str, Any]:
        return await render_3d_scene(scene)
