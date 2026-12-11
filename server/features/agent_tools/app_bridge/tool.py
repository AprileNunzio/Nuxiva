import logging
from typing import Any, Dict

from server.config.env import settings
from server.core.scanner.base import DiscoveryManifest
from server.features.agent_tools.app_bridge.runner import (
    APPS,
    MODES,
    OPS,
    BridgeFailure,
    build_request,
    call_bridge,
    default_binary,
    default_config,
)
from server.features.agent_tools.base import BaseAgentTool

logger = logging.getLogger("nuxiva.tool.app_bridge")

DESCRIPTION = (
    "Pilota programmi professionali installati sul computer, ognuno con un connettore indipendente: "
    "godot (create_project, build_scene .tscn, inspect, import, export), unity (create_project, build_scene "
    "Assets/....unity con dots per ECS e Burst, inspect, import, export con preset windows64|linux64|macos|webgl|android), "
    "unreal (build_scene Content/....umap, inspect, import in Content/...), blender (render), autocad (drawing DXF, "
    "dwg opzionale), archicad (query: is_alive|product_info|all_elements|elements_by_type, drawing DXF), "
    "freecad (model: solidi box|cylinder|sphere|cone|torus in mm con booleans fuse|cut|common, salva .FCStd ed esporta step|stl|obj; inspect), "
    "krita (convert tra kra|ora|psd|png|jpg|tif|webp), ffmpeg (media con clip.preset mp4_h264|webm_vp9|gif|mp3|wav|thumbnail, start_seconds, duration_seconds, width). "
    "Lavora solo nelle cartelle autorizzate dall'utente (project.grant + project.path relativo). "
    "Le scene usano lo stesso JSON dello strumento render_3d. Usa mode=plan per vedere cosa succederebbe, mode=run per eseguire."
)


async def run_app_bridge(app: Any, project: Any, op: Any, mode: Any = "plan") -> Dict[str, Any]:
    try:
        request = build_request(app, project, op, mode)
        reply = await call_bridge(
            default_binary(settings.NUXIVA_APP_BRIDGE_BIN),
            default_config(settings.NUXIVA_APP_BRIDGE_CONFIG, settings.DATA_DIR),
            request,
            settings.NUXIVA_APP_BRIDGE_TIMEOUT,
        )
    except BridgeFailure as failure:
        logger.warning("App bridge failed: %s", failure.code)
        return {"status": "error", "performed": False, "reason": failure.code, "app": app if app in APPS else None}
    return {**reply, "performed": mode == "run", "app": app}


class AppBridgeTool(BaseAgentTool):
    @property
    def manifest(self) -> DiscoveryManifest:
        return DiscoveryManifest(
            id="app_bridge",
            name="Software Bridge",
            category="tool",
            description=DESCRIPTION,
            icon="🧩",
            parameters={
                "type": "object",
                "properties": {
                    "app": {"type": "string", "enum": list(APPS)},
                    "project": {
                        "type": "object",
                        "properties": {"grant": {"type": "string"}, "path": {"type": "string"}},
                        "required": ["grant", "path"],
                    },
                    "op": {
                        "type": "object",
                        "description": "Operazione con campo op tra: " + ", ".join(OPS) + ".",
                        "properties": {"op": {"type": "string", "enum": list(OPS)}},
                        "required": ["op"],
                    },
                    "mode": {"type": "string", "enum": list(MODES)},
                },
                "required": ["app", "project", "op"],
            },
            metadata={"alias": "software"},
        )

    async def execute(self, app: Any = None, project: Any = None, op: Any = None, mode: Any = "plan", **kwargs: Any) -> Dict[str, Any]:
        return await run_app_bridge(app, project, op, mode)
