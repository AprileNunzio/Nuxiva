from config import env_get

PROFILES = ("full", "light")
DEFAULT = "full"


def current() -> str:
    value = env_get("NUXIVA_PROFILE", DEFAULT).strip().lower()
    return value if value in PROFILES else DEFAULT


def essential(manifest: dict) -> bool:
    return bool(manifest.get("essential"))


def starts_off(feature_id: str, manifest: dict) -> bool:
    if current() != "light" or not manifest.get("toggle"):
        return False
    return not essential(manifest)
