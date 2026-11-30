from backend import install_profile
from config import env_get, write_env
from feature_registry import registry
from tasks import background

CHOSEN_KEY = "NUXIVA_PROFILE_CHOSEN"


def chosen() -> bool:
    return env_get(CHOSEN_KEY, "").strip() == "1"


def feature_rows() -> list[dict]:
    registry.scan()
    rows = []
    for fid, manifest in registry.features.items():
        if not manifest.get("toggle") or manifest.get("surface") == "hidden":
            continue
        rows.append({"id": fid, "name": manifest.get("name", fid), "icon": manifest.get("icon", ""),
                     "category": manifest.get("category", ""), "light": install_profile.essential(manifest)})
    return sorted(rows, key=lambda r: (not r["light"], r["category"], r["name"]))


def apply(profile: str) -> dict:
    registry.scan()
    changes = registry.apply_profile(profile)
    write_env({"NUXIVA_PROFILE": profile, CHOSEN_KEY: "1"})
    background(registry.sync())
    return {"profile": profile, **changes}
