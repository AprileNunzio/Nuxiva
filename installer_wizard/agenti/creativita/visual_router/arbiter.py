import json

from config import env_get
from agenti.stage import native

DEFAULT_PRIORITY = "particles,depth_parallax,gaussian_splat,neural_radiance,diorama"

MEMORY_MB = {
    "particles": 4,
    "depth_parallax": 16,
    "diorama": 32,
    "gaussian_splat": 64,
    "neural_radiance": 96,
}

ALIASES = {
    "particles": "particles",
    "particelle": "particles",
    "gaussian_splat": "gaussian_splat",
    "gaussian": "gaussian_splat",
    "3dgs": "gaussian_splat",
    "splat": "gaussian_splat",
    "neural_radiance": "neural_radiance",
    "nerf": "neural_radiance",
    "sdf": "neural_radiance",
    "raymarching": "neural_radiance",
    "realistic": "neural_radiance",
    "depth_parallax": "depth_parallax",
    "depth": "depth_parallax",
    "parallax": "depth_parallax",
    "image_3d": "depth_parallax",
    "png_3d": "depth_parallax",
    "diorama": "diorama",
    "scene_3d": "diorama",
}


def configured_priority_csv() -> str:
    default_engine = str(env_get("NUXIVA_VISUAL_DEFAULT_ENGINE", "particles") or "particles").strip().lower()
    raw_order = str(env_get("NUXIVA_VISUAL_PRIORITY", DEFAULT_PRIORITY) or DEFAULT_PRIORITY).strip().lower()
    items = [ALIASES[p.strip()] for p in raw_order.split(",") if p.strip() in ALIASES]
    primary = ALIASES.get(default_engine, "particles")
    ordered = [primary] + [item for item in items if item != primary]
    return ",".join(ordered)


def select_visual_engine(
    chosen: str | None = None,
    priority_csv: str | None = None,
    available_memory_mb: int = 512,
) -> dict:
    csv_order = priority_csv if priority_csv is not None else configured_priority_csv()
    mem_mb = max(4, int(available_memory_mb))

    if native.lib is not None and hasattr(native.lib, "visual_route_select"):
        try:
            raw = native.lib.visual_route_select(str(chosen or ""), str(csv_order), mem_mb)
            return json.loads(raw)
        except Exception:
            pass

    priority = [ALIASES[p.strip()] for p in str(csv_order).split(",") if p.strip() in ALIASES]
    if not priority:
        priority = ["particles", "depth_parallax", "gaussian_splat", "neural_radiance", "diorama"]

    explicit = ALIASES.get(str(chosen or "").strip().lower())
    if explicit and MEMORY_MB[explicit] <= mem_mb:
        return {
            "selected_engine": explicit,
            "reason": f"Motore scelto dal CEO: {explicit}",
            "explicit_override": True,
            "memory_budget_mb": MEMORY_MB[explicit],
            "fallback_order": priority,
        }

    for candidate in priority:
        if MEMORY_MB[candidate] <= mem_mb:
            return {
                "selected_engine": candidate,
                "reason": f"Selezionato da priorità del Cervello ({candidate}) entro budget {mem_mb} MB",
                "explicit_override": False,
                "memory_budget_mb": MEMORY_MB[candidate],
                "fallback_order": priority,
            }

    return {
        "selected_engine": "particles",
        "reason": "Fallback automatico a particelle (consumo minimo di memoria e massima velocità)",
        "explicit_override": False,
        "memory_budget_mb": MEMORY_MB["particles"],
        "fallback_order": priority,
    }


async def dispatch_visual_agent(query: str, persist: bool = True) -> dict:
    from agenti.visual_router import ceo
    choice = await ceo.choose(query)
    route = select_visual_engine(None if choice == ceo.DEFER else choice)
    engine = route.get("selected_engine", "particles")
    if engine == "diorama":
        from agenti.diorama.agent import diorama_agent
        return {"route": route, "artifact": diorama_agent.run(query, persist=persist)}
    if engine == "gaussian_splat":
        from agenti.gaussian_splat import gaussian_splat_agent
        return {"route": route, "artifact": gaussian_splat_agent.run(query, persist=persist)}
    if engine == "neural_radiance":
        from agenti.neural_radiance import neural_radiance_agent
        return {"route": route, "artifact": neural_radiance_agent.run(query, persist=persist)}
    if engine == "depth_parallax":
        from agenti.depth_parallax import depth_parallax_agent
        return {"route": route, "artifact": depth_parallax_agent.run(query, persist=persist)}
    from agenti.particles import particle_agent
    return {"route": route, "artifact": particle_agent.run(query, persist=persist)}

