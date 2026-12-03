from __future__ import annotations

import re
from typing import Any, Dict, Iterable, Mapping, Set

KEEP, SIDE, CLOSE = "keep", "side", "close"
PROTECTED = ("sticky", "essential", "urgent", "standalone")
_SPLIT = re.compile(r"[_\-:]")


def family(widget_id: str) -> str:
    return _SPLIT.split(str(widget_id), 1)[0]


def protected(manifest: Mapping[str, Any]) -> bool:
    return any(manifest.get(flag) is True for flag in PROTECTED)


def related(first: str, second: str) -> bool:
    return first == second or family(first) == family(second)


def decide(instances: Iterable[Mapping[str, Any]], widgets: Mapping[str, Mapping[str, Any]], wanted: Set[str]) -> Dict[str, str]:
    plan: Dict[str, str] = {}
    for inst in instances:
        wid = str(inst.get("id"))
        manifest = widgets.get(wid, {})
        if not (inst.get("intent") or inst.get("fullscreen")) or protected(manifest) or inst.get("sticky"):
            continue
        if wid in wanted:
            plan[str(inst["key"])] = KEEP
        elif wanted and any(related(wid, other) for other in wanted):
            plan[str(inst["key"])] = SIDE
        else:
            plan[str(inst["key"])] = CLOSE
    return plan


def release_fullscreen(plan: Mapping[str, str], wanted: Set[str], instances: Mapping[str, Dict[str, Any]], widgets: Mapping[str, Mapping[str, Any]]) -> bool:
    shared = len(wanted) > 1 or any(action == SIDE for action in plan.values())
    changed = False
    for key, inst in instances.items():
        if not inst.get("fullscreen") or protected(widgets.get(str(inst.get("id")), {})) or inst.get("sticky"):
            continue
        action = plan.get(key)
        if action == CLOSE or (action is None and wanted and inst.get("id") not in wanted) or (shared and action in (KEEP, SIDE)):
            inst["fullscreen"] = False
            changed = True
    return changed


def apply(instances: Dict[str, Dict[str, Any]], widgets: Mapping[str, Mapping[str, Any]], wanted: Set[str]) -> bool:
    plan = decide(instances.values(), widgets, wanted)
    for key, action in plan.items():
        if action == CLOSE:
            instances.pop(key, None)
        elif action == SIDE:
            instances[key]["intent"] = True
    released = release_fullscreen(plan, wanted, instances, widgets)
    return released or any(action == CLOSE for action in plan.values())
