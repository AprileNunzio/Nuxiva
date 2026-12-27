import sys
from typing import List, Tuple

from actions.common import ActionError
from pilot.uia_bridge import UiNodeSnapshot


def collect_foreground_nodes(max_nodes: int = 128) -> Tuple[str, str, bool, List[UiNodeSnapshot]]:
    if sys.platform != "win32":
        raise ActionError("uia_windows_only")
    try:
        import uiautomation as auto
    except ImportError as exc:
        raise ActionError("uiautomation_package_missing") from exc

    win = auto.GetForegroundControl()
    if win is None:
        return "", "", False, []

    app_id = str(getattr(win, "ProcessId", ""))
    title = str(getattr(win, "Name", "") or "")
    focused = auto.GetFocusedControl()
    is_pw = bool(getattr(focused, "IsPassword", False)) if focused is not None else False

    snapshots: List[UiNodeSnapshot] = []
    for idx, ctrl in enumerate(win.GetChildren()):
        if idx >= max_nodes:
            break
        rect = getattr(ctrl, "BoundingRectangle", None)
        x = int(rect.left) if rect else 0
        y = int(rect.top) if rect else 0
        w = int(rect.width()) if rect else 0
        h = int(rect.height()) if rect else 0
        snapshots.append(
            UiNodeSnapshot(
                node_id=str(getattr(ctrl, "AutomationId", "") or f"node_{idx}"),
                role=str(getattr(ctrl, "ControlTypeName", "") or "control"),
                label=str(getattr(ctrl, "Name", "") or ""),
                clickable=bool(getattr(ctrl, "IsEnabled", False)),
                is_password=bool(getattr(ctrl, "IsPassword", False)),
                x=x,
                y=y,
                width=max(0, w),
                height=max(0, h),
            )
        )
    return app_id, title, is_pw, snapshots
