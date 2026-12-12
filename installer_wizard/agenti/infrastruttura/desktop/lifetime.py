"""How long a widget stays on the display when nothing says otherwise.

An explicit lifetime always wins (0 means it stays until dismissed). Live widgets (they refresh by themselves), sticky and
essential ones stay too. Everything else a request pulled onto the display fades after a while, so the page does not fill up.
"""

GENERATED = 900.0
BUILT_IN = 1800.0


def lifetime(ttl, spec: dict, manifest: dict):
    if ttl is not None:
        return ttl
    declared = (spec or {}).get("ttl", manifest.get("ttl"))
    if declared is not None:
        return declared
    if manifest.get("sticky") or manifest.get("essential") or manifest.get("refresh") or manifest.get("standalone"):
        return None
    return GENERATED if manifest.get("source") in ("ai", "user") else BUILT_IN
