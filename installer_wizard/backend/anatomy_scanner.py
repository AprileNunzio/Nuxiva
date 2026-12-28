from __future__ import annotations

import json
import logging
import os
import re
import shutil
import tomllib
from pathlib import Path
from typing import Any

from config import STATE_DIR
from provider_config import ProviderConfigError, clean_config, resolved_params, validate_params

log = logging.getLogger("nuxiva.anatomy_scanner")

REPO_ROOT = Path(__file__).resolve().parents[2]
ARCHITECTURE_FILE = REPO_ROOT / "contracts" / "architecture.json"
PROFILES_DIR = REPO_ROOT / "profiles"

DOMAIN_IDS = (
    "nervous_system",
    "senses",
    "mind",
    "reflexes",
    "action",
    "devices",
    "embodiment",
    "habitat",
    "immune",
    "skills",
    "interfaces",
    "platform",
)

ID_RE = re.compile(r"^[a-z0-9][a-z0-9_-]{1,63}$")
MAX_CHAIN_LENGTH = 8
SLOT_RE = re.compile(r"^[a-z0-9_]+(\.[a-z0-9_]+){1,3}$")


def user_algorithms_dir() -> Path:
    return Path(os.environ.get("NUXIVA_ALGORITHMS_DIR", str(STATE_DIR / "algorithms")))


def selection_state_file() -> Path:
    return Path(os.environ.get("NUXIVA_ALGORITHM_PROFILE_FILE", str(STATE_DIR / "algorithm_profile.json")))


def _load_architecture() -> list[dict[str, Any]]:
    if ARCHITECTURE_FILE.is_file():
        try:
            data = json.loads(ARCHITECTURE_FILE.read_text(encoding="utf-8"))
            domains = data.get("domains")
            if isinstance(domains, list):
                return domains
        except Exception as exc:
            log.warning("Impossibile leggere %s: %s", ARCHITECTURE_FILE, exc)
    return [{"id": d, "label_en": d.replace("_", " ").title(), "label_it": d.replace("_", " ").title()} for d in DOMAIN_IDS]


def _parse_manifest(path: Path) -> dict[str, Any]:
    raw = path.read_text(encoding="utf-8")
    if path.suffix == ".toml":
        return tomllib.loads(raw)
    return json.loads(raw)


def _normalize_entry(data: dict[str, Any], path: Path, default_source: str) -> dict[str, Any]:
    algo = data.get("algorithm") if isinstance(data.get("algorithm"), dict) else data
    if not isinstance(algo, dict):
        raise ValueError("manifest_missing_algorithm_section")

    algo_id = str(algo.get("id", "")).strip()
    name = str(algo.get("name", algo_id)).strip()
    slot = str(algo.get("slot", "")).strip()
    if not ID_RE.match(algo_id):
        raise ValueError(f"invalid_algorithm_id:{algo_id}")
    if not SLOT_RE.match(slot):
        raise ValueError(f"invalid_slot:{slot}")

    parts = slot.split(".")
    reqs = data.get("requirements") if isinstance(data.get("requirements"), dict) else {}
    metrics = data.get("metrics") if isinstance(data.get("metrics"), dict) else {}
    config = clean_config(data.get("config"))
    source = str(algo.get("source") or default_source).strip()
    if source not in ("system", "store", "local") or default_source != "system":
        source = default_source

    return {
        "id": algo_id,
        "name": name or algo_id,
        "description": str(algo.get("description", "")).strip(),
        "version": str(algo.get("version", "1.0.0")).strip(),
        "slot": slot,
        "domain": parts[0],
        "subdomain": parts[1] if len(parts) > 1 else "",
        "capability": parts[2] if len(parts) > 2 else parts[-1],
        "contract": str(algo.get("contract", f"{slot}@1")).strip(),
        "author": str(algo.get("author", "Nuxiva" if source == "system" else "Community")).strip(),
        "license": str(algo.get("license", "")).strip(),
        "language": str(algo.get("language", "python")).strip(),
        "is_default": bool(algo.get("default", False)),
        "source": source,
        "crate": str(algo.get("crate", "")).strip(),
        "module": str(algo.get("module", "")).strip(),
        "entrypoint": str(algo.get("entrypoint", "")).strip(),
        "requirements": {
            "ram_mb": int(reqs.get("ram_mb", 0)) if str(reqs.get("ram_mb", "")).isdigit() else 0,
            "gpu": str(reqs.get("gpu", "none")),
            "platforms": list(reqs.get("platforms", [])) if isinstance(reqs.get("platforms"), list) else [],
        },
        "permissions": data.get("permissions") if isinstance(data.get("permissions"), dict) else {},
        "metrics": metrics,
        "config": config,
        "manifest_path": str(path),
    }


def _iter_manifest_files(root: Path, *, require_algorithms_parent: bool) -> list[Path]:
    if not root.exists():
        return []
    found: list[Path] = []
    for name in ("manifest.toml", "manifest.json"):
        for path in sorted(root.rglob(name)):
            if require_algorithms_parent and "algorithms" not in path.parts:
                continue
            found.append(path)
    return found


def load_profiles(profiles_dir: Path | None = None) -> dict[str, dict[str, Any]]:
    base = profiles_dir or PROFILES_DIR
    profiles: dict[str, dict[str, Any]] = {}
    if not base.exists():
        return profiles
    for path in sorted(base.glob("*.toml")):
        try:
            parsed = tomllib.loads(path.read_text(encoding="utf-8"))
        except Exception as exc:
            log.warning("Profilo non valido %s: %s", path, exc)
            continue
        meta = parsed.get("meta") if isinstance(parsed.get("meta"), dict) else {}
        pid = str(meta.get("id") or path.stem).strip()
        selections = parsed.get("selections") if isinstance(parsed.get("selections"), dict) else {}
        profiles[pid] = {
            "id": pid,
            "name": str(meta.get("name") or pid),
            "name_it": str(meta.get("name_it") or meta.get("name") or pid),
            "selections": {str(k): str(v) for k, v in selections.items()},
        }
    return profiles


def load_user_state() -> dict[str, Any]:
    path = selection_state_file()
    if not path.is_file():
        return {"profile": "default", "overrides": {}, "chains": {}, "params": {}}
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
        profile = str(raw.get("profile") or "default")
        overrides = raw.get("overrides") if isinstance(raw.get("overrides"), dict) else {}
        chains = raw.get("chains") if isinstance(raw.get("chains"), dict) else {}
        return {
            "profile": profile,
            "overrides": {str(k): str(v) for k, v in overrides.items()},
            "chains": {str(k): [str(i) for i in v][:MAX_CHAIN_LENGTH] for k, v in chains.items() if isinstance(v, list)},
            "params": raw.get("params") if isinstance(raw.get("params"), dict) else {},
        }
    except Exception as exc:
        log.warning("Impossibile leggere %s: %s", path, exc)
        return {"profile": "default", "overrides": {}, "chains": {}, "params": {}}


def save_user_state(state: dict[str, Any]) -> None:
    path = selection_state_file()
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(state, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    tmp.replace(path)


class AnatomyScanner:
    """Scans built-in anatomical directories and Store-installed algorithms."""

    def __init__(self, repo_root: Path | None = None, user_dir: Path | None = None):
        self.repo_root = repo_root or REPO_ROOT
        self._user_dir_override = user_dir

    @property
    def user_dir(self) -> Path:
        return self._user_dir_override if self._user_dir_override is not None else user_algorithms_dir()

    def scan(self) -> dict[str, Any]:
        domains = _load_architecture()
        profiles = load_profiles(self.repo_root / "profiles")
        state = load_user_state()
        active_profile = state["profile"] if state["profile"] in profiles else "default"
        profile_selections = (profiles.get(active_profile) or {}).get("selections", {})
        overrides: dict[str, str] = state["overrides"]
        chains: dict[str, list[str]] = state["chains"]
        stored_params: dict[str, Any] = state["params"]

        by_slot: dict[str, list[dict[str, Any]]] = {}
        seen_keys: set[tuple[str, str]] = set()
        errors: list[dict[str, str]] = []

        roots: list[tuple[Path, str, bool]] = [
            (self.repo_root / d, "system", True) for d in DOMAIN_IDS
        ]
        roots.append((self.user_dir, "store", False))

        for root, default_source, require_algo_dir in roots:
            for manifest_path in _iter_manifest_files(root, require_algorithms_parent=require_algo_dir):
                try:
                    entry = _normalize_entry(_parse_manifest(manifest_path), manifest_path, default_source)
                except Exception as exc:
                    errors.append({"path": str(manifest_path), "error": str(exc)})
                    continue
                key = (entry["slot"], entry["id"])
                if key in seen_keys:
                    continue
                seen_keys.add(key)
                by_slot.setdefault(entry["slot"], []).append(entry)

        slots: list[dict[str, Any]] = []
        total_algorithms = 0
        store_algorithms = 0
        custom_selections = 0

        for slot_id in sorted(by_slot):
            algos = sorted(by_slot[slot_id], key=lambda a: (not a["is_default"], a["source"] != "system", a["name"].lower()))
            total_algorithms += len(algos)
            store_algorithms += sum(1 for a in algos if a["source"] != "system")
            algo_ids = {a["id"] for a in algos}

            default_algo = next((a["id"] for a in algos if a["is_default"]), algos[0]["id"])
            override = overrides.get(slot_id)
            preset = profile_selections.get(slot_id)

            if override and override in algo_ids:
                active_algo = override
                selection_source = "user"
            elif preset and preset in algo_ids:
                active_algo = preset
                selection_source = "profile"
            else:
                active_algo = default_algo
                selection_source = "default"

            is_custom = active_algo != default_algo
            if is_custom:
                custom_selections += 1

            known = {a["id"] for a in algos}
            fallbacks: list[str] = []
            for candidate in chains.get(slot_id, []):
                if candidate in known and candidate not in fallbacks:
                    fallbacks.append(candidate)
            effective: list[str] = []
            for candidate in [active_algo, *fallbacks, default_algo]:
                if candidate not in effective:
                    effective.append(candidate)

            slot_params: dict[str, dict[str, Any]] = {}
            for algo in algos:
                if algo["config"]["params"]:
                    slot_params[algo["id"]] = resolved_params(algo["config"], (stored_params.get(slot_id) or {}).get(algo["id"]))

            parts = slot_id.split(".")
            slots.append({
                "slot": slot_id,
                "domain": parts[0],
                "subdomain": parts[1] if len(parts) > 1 else "",
                "capability": parts[2] if len(parts) > 2 else parts[-1],
                "default_algorithm": default_algo,
                "active_algorithm": active_algo,
                "selection_source": selection_source,
                "is_custom": is_custom,
                "fallback_chain": fallbacks,
                "effective_chain": effective,
                "params": slot_params,
                "algorithms": algos,
            })

        return {
            "domains": domains,
            "slots": slots,
            "profiles": list(profiles.values()),
            "active_profile": active_profile,
            "overrides": overrides,
            "counts": {
                "domains": len(domains),
                "slots": len(slots),
                "algorithms": total_algorithms,
                "store_algorithms": store_algorithms,
                "custom_selections": custom_selections,
                "errors": len(errors),
            },
            "errors": errors,
        }

    def select_algorithm(self, slot: str, algorithm_id: str) -> dict[str, Any]:
        snapshot = self.scan()
        slot_obj = next((s for s in snapshot["slots"] if s["slot"] == slot), None)
        if slot_obj is None:
            raise KeyError(f"unknown_slot:{slot}")

        state = load_user_state()
        if algorithm_id in ("", "default", "auto"):
            state["overrides"].pop(slot, None)
        else:
            valid_ids = {a["id"] for a in slot_obj["algorithms"]}
            if algorithm_id not in valid_ids:
                raise ValueError(f"unknown_algorithm:{algorithm_id}")
            if algorithm_id == slot_obj["default_algorithm"]:
                state["overrides"].pop(slot, None)
            else:
                state["overrides"][slot] = algorithm_id
        save_user_state(state)
        return self.scan()

    def set_chain(self, slot: str, fallbacks: list[str]) -> dict[str, Any]:
        snapshot = self.scan()
        slot_obj = next((s for s in snapshot["slots"] if s["slot"] == slot), None)
        if slot_obj is None:
            raise KeyError(f"unknown_slot:{slot}")
        if not isinstance(fallbacks, list) or len(fallbacks) > MAX_CHAIN_LENGTH:
            raise ValueError("invalid_chain")
        known = {a["id"] for a in slot_obj["algorithms"]}
        cleaned: list[str] = []
        for candidate in fallbacks:
            candidate = str(candidate).strip()
            if candidate not in known:
                raise ValueError(f"unknown_algorithm:{candidate}")
            if candidate in cleaned:
                raise ValueError(f"duplicate_algorithm:{candidate}")
            cleaned.append(candidate)
        state = load_user_state()
        if cleaned:
            state["chains"][slot] = cleaned
        else:
            state["chains"].pop(slot, None)
        save_user_state(state)
        return self.scan()

    def set_params(self, slot: str, algorithm_id: str, values: Any) -> dict[str, Any]:
        snapshot = self.scan()
        slot_obj = next((s for s in snapshot["slots"] if s["slot"] == slot), None)
        if slot_obj is None:
            raise KeyError(f"unknown_slot:{slot}")
        algo = next((a for a in slot_obj["algorithms"] if a["id"] == algorithm_id), None)
        if algo is None:
            raise ValueError(f"unknown_algorithm:{algorithm_id}")
        try:
            cleaned = validate_params(algo["config"], values)
        except ProviderConfigError as exc:
            raise ValueError(str(exc)) from exc
        state = load_user_state()
        bucket = state["params"].setdefault(slot, {})
        merged = {**(bucket.get(algorithm_id) or {}), **cleaned}
        if merged:
            bucket[algorithm_id] = merged
        else:
            bucket.pop(algorithm_id, None)
        save_user_state(state)
        return self.scan()

    def set_profile(self, profile_id: str, *, clear_overrides: bool = False) -> dict[str, Any]:
        profiles = load_profiles(self.repo_root / "profiles")
        if profile_id not in profiles:
            raise ValueError(f"unknown_profile:{profile_id}")
        state = load_user_state()
        state["profile"] = profile_id
        if clear_overrides:
            state["overrides"] = {}
        save_user_state(state)
        return self.scan()

    def active_for(self, slot: str) -> dict[str, Any] | None:
        snapshot = self.scan()
        for s in snapshot["slots"]:
            if s["slot"] == slot:
                return next((a for a in s["algorithms"] if a["id"] == s["active_algorithm"]), None)
        return None


def install_store_algorithm(pkg: dict[str, Any], user_dir: Path | None = None) -> Path | None:
    """Materialize a Nuxiva Store algorithm package into the scanned user algorithms folder."""
    slot = str(pkg.get("slot") or "").strip()
    algo_id = str(pkg.get("algorithm_id") or pkg.get("id") or "").strip()
    if not slot or not SLOT_RE.match(slot) or not ID_RE.match(algo_id):
        return None

    base = user_dir if user_dir is not None else user_algorithms_dir()
    target_dir = base / Path(*slot.split(".")) / algo_id
    target_dir.mkdir(parents=True, exist_ok=True)
    manifest = {
        "algorithm": {
            "id": algo_id,
            "name": str(pkg.get("title") or pkg.get("name") or algo_id),
            "description": str(pkg.get("description") or ""),
            "version": str(pkg.get("version") or "1.0.0"),
            "slot": slot,
            "contract": str(pkg.get("contract") or f"{slot}@1"),
            "author": str(pkg.get("author") or pkg.get("repository_name") or "Nuxiva Store"),
            "license": str(pkg.get("license") or "Community"),
            "language": str(pkg.get("language") or "python"),
            "default": False,
            "source": "store",
            "entrypoint": str(pkg.get("entrypoint") or ""),
        },
        "requirements": {
            "ram_mb": int(float(pkg.get("size_gb", 0.1)) * 1024) if pkg.get("ram_mb") is None else int(pkg["ram_mb"]),
            "gpu": str(pkg.get("gpu") or "none"),
            "platforms": list(pkg.get("platforms") or ["linux-x86_64", "linux-arm64"]),
        },
    }
    manifest_file = target_dir / "manifest.json"
    manifest_file.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return manifest_file


def uninstall_store_algorithm(item_id: str, user_dir: Path | None = None) -> bool:
    """Remove a Store-installed algorithm directory by id."""
    if not ID_RE.match(item_id):
        return False
    base = user_dir if user_dir is not None else user_algorithms_dir()
    if not base.exists():
        return False
    removed = False
    for path in list(base.rglob(item_id)):
        if path.is_dir() and ((path / "manifest.json").is_file() or (path / "manifest.toml").is_file()):
            shutil.rmtree(path, ignore_errors=True)
            removed = True
    return removed


scanner = AnatomyScanner()
