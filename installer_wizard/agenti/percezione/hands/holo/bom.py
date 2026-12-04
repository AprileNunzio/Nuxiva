import json

import native_module

MAX_EXTENT_MM = 1_000_000.0
GRID = 0.01
NOTE = "bbox_mm and material_hint are visual estimates from the model, not engineering data"


def _material(part: dict) -> str:
    if part.get("soft"):
        return "soft"
    return "metallic" if float(part.get("metal", 0) or 0) >= 0.5 else "solid"


def _fallback(scene: dict, extent_mm: float) -> dict:
    parts = scene.get("parts")
    if not isinstance(parts, list) or not parts:
        raise ValueError("holo_no_parts")
    radius = max(float(scene.get("radius", 1.0) or 0), 1e-12)
    scale = extent_mm / (2.0 * radius)
    buckets: dict[tuple, dict] = {}
    for part in parts:
        half = [float(h) for h in part.get("half", [0, 0, 0])[:3]]
        key = (str(part.get("group", "")), str(part.get("shape", "")), tuple(round(h / GRID) for h in half),
               str(part.get("color", "")), _material(part), part.get("hypothesis") is True)
        bucket = buckets.setdefault(key, {"names": [], "info": str(part.get("info", "")), "half": half})
        bucket["names"].append(str(part.get("name", "")))
    groups: dict[str, list] = {}
    for index, (key, bucket) in enumerate(sorted(buckets.items()), start=1):
        group, shape, _, color, material, hypothesis = key
        groups.setdefault(group, []).append({
            "id": f"P{index:03d}", "shape": shape, "qty": len(bucket["names"]), "names": bucket["names"], "info": bucket["info"],
            "color": color, "material_hint": material, "bbox_mm": [round(h * 2.0 * scale, 1) for h in bucket["half"]],
            "hypothesis": hypothesis, "provenance": "hypothesis" if hypothesis else "estimated"})
    return {"title": str(scene.get("title", "")), "total_parts": len(parts), "extent_mm": extent_mm,
            "groups": [{"group": name, "items": items} for name, items in sorted(groups.items())], "notes": [NOTE]}


def build(scene: dict, extent_mm: float) -> dict:
    if not isinstance(scene, dict):
        raise ValueError("holo_bad_json")
    if not 0 < extent_mm <= MAX_EXTENT_MM:
        raise ValueError("holo_bad_model")
    engine = native_module.feature("holo_bom")
    if engine is None:
        native_module.python_fallback("holo")
        return _fallback(scene, extent_mm)
    return json.loads(engine(json.dumps(scene, ensure_ascii=False, separators=(",", ":")), extent_mm))
