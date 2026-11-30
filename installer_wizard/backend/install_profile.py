from config import env_get

LIGHT = frozenset({
    "agent",
    "auto_update",
    "backup",
    "ear",
    "google",
    "governor",
    "team",
    "telegram",
    "understanding",
    "vault",
})
PROFILES = {"full": None, "light": LIGHT}
DEFAULT = "full"


def current() -> str:
    value = env_get("NUXIVA_PROFILE", DEFAULT).strip().lower()
    return value if value in PROFILES else DEFAULT


def starts_off(feature_id: str, manifest: dict) -> bool:
    keep = PROFILES[current()]
    if keep is None or not manifest.get("toggle"):
        return False
    return feature_id not in keep
