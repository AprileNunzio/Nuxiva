from __future__ import annotations

import os
import re
from pathlib import Path
from typing import Any

MAX_PARAMS = 16
MAX_SECRETS = 8
MAX_STRING = 512
PARAM_TYPES = ("str", "int", "float", "bool")
NAME_RE = re.compile(r"^[a-z][a-z0-9_]{1,31}$")
SECRET_VALUE_RE = re.compile(r"^[\x21-\x7e]{8,512}$")


class ProviderConfigError(ValueError):
    pass


def clean_config(raw: Any) -> dict[str, Any]:
    if not isinstance(raw, dict):
        return {"params": {}, "secrets": []}
    params: dict[str, dict[str, Any]] = {}
    raw_params = raw.get("params") if isinstance(raw.get("params"), dict) else {}
    for name, spec in list(raw_params.items())[:MAX_PARAMS]:
        if not NAME_RE.match(str(name)) or not isinstance(spec, dict):
            continue
        kind = str(spec.get("type", "str"))
        if kind not in PARAM_TYPES:
            continue
        entry: dict[str, Any] = {"type": kind, "label": str(spec.get("label", name))[:80]}
        for bound in ("min", "max"):
            if kind in ("int", "float") and isinstance(spec.get(bound), (int, float)) and not isinstance(spec.get(bound), bool):
                entry[bound] = spec[bound]
        if kind == "str" and isinstance(spec.get("choices"), list):
            entry["choices"] = [str(c)[:64] for c in spec["choices"][:32]]
        try:
            entry["default"] = coerce(entry, spec.get("default", _zero(kind)))
        except ProviderConfigError:
            entry["default"] = _zero(kind)
        params[str(name)] = entry
    secrets = []
    for name in list(raw.get("secrets") or [])[:MAX_SECRETS]:
        if NAME_RE.match(str(name)) and str(name) not in secrets:
            secrets.append(str(name))
    return {"params": params, "secrets": secrets}


def _zero(kind: str) -> Any:
    return {"str": "", "int": 0, "float": 0.0, "bool": False}[kind]


def coerce(spec: dict[str, Any], value: Any) -> Any:
    kind = spec["type"]
    if kind == "bool":
        if not isinstance(value, bool):
            raise ProviderConfigError("invalid_bool")
        return value
    if kind in ("int", "float"):
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            raise ProviderConfigError("invalid_number")
        number = int(value) if kind == "int" and float(value).is_integer() else float(value)
        if kind == "int" and not isinstance(number, int):
            raise ProviderConfigError("invalid_integer")
        if number != number or number in (float("inf"), float("-inf")):
            raise ProviderConfigError("invalid_number")
        if "min" in spec and number < spec["min"]:
            raise ProviderConfigError("below_minimum")
        if "max" in spec and number > spec["max"]:
            raise ProviderConfigError("above_maximum")
        return number
    if not isinstance(value, str) or len(value) > MAX_STRING or any(ord(c) < 32 for c in value):
        raise ProviderConfigError("invalid_string")
    if spec.get("choices") and value not in spec["choices"]:
        raise ProviderConfigError("not_in_choices")
    return value


def validate_params(config: dict[str, Any], values: Any) -> dict[str, Any]:
    if not isinstance(values, dict):
        raise ProviderConfigError("invalid_params")
    cleaned: dict[str, Any] = {}
    for name, value in values.items():
        spec = config["params"].get(str(name))
        if spec is None:
            raise ProviderConfigError(f"unknown_param:{name}")
        cleaned[str(name)] = coerce(spec, value)
    return cleaned


def resolved_params(config: dict[str, Any], stored: Any) -> dict[str, Any]:
    stored = stored if isinstance(stored, dict) else {}
    out: dict[str, Any] = {}
    for name, spec in config["params"].items():
        try:
            out[name] = coerce(spec, stored[name]) if name in stored else spec["default"]
        except ProviderConfigError:
            out[name] = spec["default"]
    return out


def vault_paths() -> tuple[Path, Path]:
    from config import ETC_DIR
    base = Path(os.environ.get("NUXIVA_PROVIDER_VAULT_DIR", str(ETC_DIR)))
    return base / "provider.vault", base / "provider.key"


class ProviderSecrets:
    def __init__(self) -> None:
        self._sealed = None

    def _store(self):
        from sealed import SealedFile
        data_path, key_path = vault_paths()
        if self._sealed is None or self._sealed.data_path != data_path:
            data_path.parent.mkdir(parents=True, exist_ok=True)
            self._sealed = SealedFile(data_path, key_path)
        return self._sealed

    def _load(self) -> dict[str, dict[str, str]]:
        data = self._store().load()
        return data if isinstance(data, dict) else {}

    @staticmethod
    def _key(slot: str, algo_id: str) -> str:
        return f"{slot}/{algo_id}"

    def names_set(self, slot: str, algo_id: str) -> list[str]:
        return sorted(self._load().get(self._key(slot, algo_id), {}))

    def get(self, slot: str, algo_id: str, allowed: list[str]) -> dict[str, str]:
        stored = self._load().get(self._key(slot, algo_id), {})
        return {name: stored[name] for name in allowed if name in stored}

    def set(self, slot: str, algo_id: str, allowed: list[str], name: str, value: str) -> None:
        if name not in allowed:
            raise ProviderConfigError(f"unknown_secret:{name}")
        if not SECRET_VALUE_RE.match(value or ""):
            raise ProviderConfigError("invalid_secret_value")
        data = self._load()
        data.setdefault(self._key(slot, algo_id), {})[name] = value
        self._store().save(data)

    def delete(self, slot: str, algo_id: str, name: str) -> bool:
        data = self._load()
        bucket = data.get(self._key(slot, algo_id), {})
        if name not in bucket:
            return False
        del bucket[name]
        if not bucket:
            data.pop(self._key(slot, algo_id), None)
        self._store().save(data)
        return True


provider_secrets = ProviderSecrets()
