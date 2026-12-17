from __future__ import annotations

import json
import logging
import re
import time
from typing import Any, Optional

from config import STATE_DIR
from agenti.store.integrity import validate_package_security_contract
from agenti.store.netguard import UnsafeUrl, validate_public_https_url
from agenti.store.repository_index import MAX_INDEX_BYTES, IndexInvalid, parse_index, verify_index
from agenti.store.safe_fetch import FetchError, fetch_bytes

log = logging.getLogger("nuxiva.store.repositories")

REPOS_FILE = STATE_DIR / "store_repositories.json"
INSTALLED_CUSTOM_FILE = STATE_DIR / "store_custom_installed.json"

OFFICIAL_REPOSITORY: dict[str, Any] = {
    "id": "official",
    "name": "Repository Ufficiale Nuxiva",
    "url": "builtin://nuxiva-core",
    "description": "Componenti, modelli neurali ed estensioni modulari certificate Nuxiva OS",
    "official": True,
    "enabled": True,
    "created_at": 0,
}


def _ensure_dirs() -> None:
    STATE_DIR.mkdir(parents=True, exist_ok=True)


def load_repositories() -> list[dict[str, Any]]:
    _ensure_dirs()
    if not REPOS_FILE.is_file():
        return [dict(OFFICIAL_REPOSITORY)]
    try:
        data = json.loads(REPOS_FILE.read_text(encoding="utf-8"))
        if not isinstance(data, list):
            data = []
    except Exception as exc:
        log.warning("Impossibile leggere store_repositories.json: %s", exc)
        data = []

    # Ensure official repo is always first
    cleaned: list[dict[str, Any]] = [dict(OFFICIAL_REPOSITORY)]
    for repo in data:
        if isinstance(repo, dict) and repo.get("id") != "official":
            cleaned.append(repo)
    return cleaned


def save_repositories(repos: list[dict[str, Any]]) -> None:
    _ensure_dirs()
    # Never persist official repo into user custom file or keep it normalized
    custom_only = [r for r in repos if isinstance(r, dict) and r.get("id") != "official"]
    temp_file = STATE_DIR / f".store_repositories_{int(time.time()*1000)}.tmp"
    try:
        temp_file.write_text(json.dumps(custom_only, indent=2, ensure_ascii=False), encoding="utf-8")
        temp_file.replace(REPOS_FILE)
    except Exception as exc:
        log.error("Errore salvataggio repository store: %s", exc)
        if temp_file.is_file():
            temp_file.unlink(missing_ok=True)
        raise


def load_installed_custom() -> set[str]:
    _ensure_dirs()
    if not INSTALLED_CUSTOM_FILE.is_file():
        return set()
    try:
        data = json.loads(INSTALLED_CUSTOM_FILE.read_text(encoding="utf-8"))
        if isinstance(data, list):
            return set(data)
    except Exception:
        pass
    return set()


def set_custom_package_installed(item_id: str, installed: bool) -> None:
    _ensure_dirs()
    current = load_installed_custom()
    if installed:
        current.add(item_id)
    else:
        current.discard(item_id)

    temp_file = STATE_DIR / f".store_custom_installed_{int(time.time()*1000)}.tmp"
    try:
        temp_file.write_text(json.dumps(sorted(list(current)), indent=2), encoding="utf-8")
        temp_file.replace(INSTALLED_CUSTOM_FILE)
    except Exception as exc:
        log.error("Errore salvataggio pacchetti custom installati: %s", exc)
        if temp_file.is_file():
            temp_file.unlink(missing_ok=True)
        raise


MAX_PACKAGES_PER_REPOSITORY = 200
MAX_HOSTS_PER_PACKAGE = 16
MAX_CAPABILITIES = 32
PACKAGE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9_.-]{0,63}$")
SLOT_PATTERN = re.compile(r"^[a-z0-9_]+(\.[a-z0-9_]+){1,3}$")
CHECKSUM_RE = re.compile(r"^(sha256:)?[0-9a-f]{64}$")
VERSION_PATTERN = re.compile(r"^[0-9A-Za-z][0-9A-Za-z.+_-]{0,31}$")


def validate_repository_url(url: str) -> str:
    try:
        return validate_public_https_url(url)
    except UnsafeUrl as exc:
        raise ValueError(f"URL del repository non consentito: {exc}") from exc


def _clean_text(value: Any, limit: int) -> str:
    return "".join(c for c in str(value or "") if c.isprintable())[:limit].strip()


def _clean_hosts(values: Any) -> list[str]:
    hosts: list[str] = []
    for value in list(values or [])[:MAX_HOSTS_PER_PACKAGE]:
        host = str(value).strip().lower()
        if re.fullmatch(r"[0-9.]+", host) or ":" in host:
            continue
        if re.match(r"^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+$", host) and host not in hosts:
            hosts.append(host)
    return hosts


def _normalize_package(repo_id: str, pkg: dict[str, Any], default_author: str) -> Optional[dict[str, Any]]:
    raw_id = str(pkg.get("id") or "").strip()
    if not PACKAGE_ID_RE.match(raw_id) or not pkg.get("title"):
        return None
    try:
        valid, _ = validate_package_security_contract(pkg)
    except (TypeError, ValueError):
        return None
    if not valid:
        return None
    install_url = str(pkg.get("install_url") or "").strip()
    if install_url:
        try:
            install_url = validate_public_https_url(install_url)
        except UnsafeUrl:
            return None
    checksum = str(pkg.get("checksum") or pkg.get("integrity") or "").strip().lower()
    if checksum and not CHECKSUM_RE.match(checksum):
        return None
    slot = str(pkg.get("slot") or "").strip()
    if slot and not SLOT_PATTERN.match(slot):
        return None
    version = str(pkg.get("version") or "1.0.0").strip()
    if not VERSION_PATTERN.match(version):
        return None
    try:
        size_gb = min(max(float(pkg.get("size_gb", 0.5)), 0.0), 1024.0)
    except (TypeError, ValueError):
        return None
    algorithm_id = str(pkg.get("algorithm_id") or raw_id).strip()
    if not PACKAGE_ID_RE.match(algorithm_id):
        return None
    return {
        "id": f"{repo_id}:{raw_id}",
        "raw_id": raw_id,
        "category": _clean_text(pkg.get("category", "productivity"), 40) or "productivity",
        "title": _clean_text(pkg["title"], 120),
        "description": _clean_text(pkg.get("description", ""), 600),
        "size_gb": size_gb,
        "removable": bool(pkg.get("removable", True)),
        "install_url": install_url,
        "capabilities": [_clean_text(c, 64) for c in list(pkg.get("capabilities") or [])[:MAX_CAPABILITIES]],
        "allowed_hosts": _clean_hosts(pkg.get("allowed_hosts")),
        "checksum": checksum,
        "slot": slot,
        "algorithm_id": algorithm_id,
        "author": _clean_text(pkg.get("author") or default_author, 80),
        "version": version,
        "language": _clean_text(pkg.get("language") or "python", 16),
        "contract": _clean_text(pkg.get("contract") or "", 200),
    }


def add_repository(name: str, url: str, description: str = "", packages: Optional[list[dict[str, Any]]] = None) -> dict[str, Any]:
    name_clean = str(name or "").strip()
    if not name_clean or len(name_clean) > 80:
        raise ValueError("Il nome del repository deve contenere tra 1 e 80 caratteri.")

    url_clean = validate_repository_url(url)
    slug = re.sub(r"[^a-zA-Z0-9_-]", "_", name_clean.lower())[:32].strip("_") or "custom_repo"

    repos = load_repositories()
    base_id = f"repo_{slug}"
    repo_id = base_id
    counter = 1
    while any(r.get("id") == repo_id for r in repos):
        counter += 1
        repo_id = f"{base_id}_{counter}"

    cached_packages: list[dict[str, Any]] = []
    if packages and isinstance(packages, list):
        for pkg in packages[:MAX_PACKAGES_PER_REPOSITORY]:
            if isinstance(pkg, dict):
                normalized = _normalize_package(repo_id, pkg, name_clean)
                if normalized is not None:
                    cached_packages.append(normalized)

    new_repo: dict[str, Any] = {
        "id": repo_id,
        "name": name_clean,
        "url": url_clean,
        "description": str(description or "").strip() or "Repository personale configurato dall'utente",
        "official": False,
        "enabled": True,
        "trust": "manual",
        "sequence": 0,
        "created_at": time.time(),
        "packages": cached_packages,
        "packages_count": len(cached_packages),
    }

    repos.append(new_repo)
    save_repositories(repos)
    return new_repo


def remove_repository(repo_id: str) -> bool:
    if repo_id == "official":
        raise ValueError("Il repository ufficiale Nuxiva non puo essere rimosso.")
    repos = load_repositories()
    filtered = [r for r in repos if r.get("id") != repo_id]
    if len(filtered) == len(repos):
        return False
    save_repositories(filtered)
    return True


def get_custom_packages() -> list[dict[str, Any]]:
    repos = load_repositories()
    installed = load_installed_custom()
    custom_items: list[dict[str, Any]] = []

    for repo in repos:
        if repo.get("official") or not repo.get("enabled"):
            continue
        repo_id = repo.get("id", "")
        repo_name = repo.get("name", "Repository Personale")
        packages = repo.get("packages", [])
        if isinstance(packages, list):
            for pkg in packages:
                pkg_id = pkg.get("id")
                if not pkg_id:
                    continue
                is_inst = pkg_id in installed
                custom_items.append({
                    "id": pkg_id,
                    "raw_id": pkg.get("raw_id", ""),
                    "category": pkg.get("category", "productivity"),
                    "title": pkg.get("title", "App"),
                    "description": pkg.get("description", ""),
                    "size_gb": float(pkg.get("size_gb", 0.5)),
                    "installed": is_inst,
                    "removable": True,
                    "source": "custom",
                    "repository_id": repo_id,
                    "repository_name": repo_name,
                    "slot": pkg.get("slot", ""),
                    "algorithm_id": pkg.get("algorithm_id") or pkg.get("raw_id", ""),
                    "author": pkg.get("author", repo_name),
                    "version": pkg.get("version", "1.0.0"),
                    "language": pkg.get("language", "python"),
                    "contract": pkg.get("contract", ""),
                    "install_url": pkg.get("install_url", ""),
                    "checksum": pkg.get("checksum", ""),
                    "allowed_hosts": list(pkg.get("allowed_hosts") or []),
                    "capabilities": list(pkg.get("capabilities") or []),
                })
    return custom_items


def find_custom_package(item_id: str) -> Optional[dict[str, Any]]:
    items = get_custom_packages()
    for it in items:
        if it.get("id") == item_id:
            return it
    return None


def get_repository(repo_id: str) -> Optional[dict[str, Any]]:
    return next((r for r in load_repositories() if r.get("id") == repo_id), None)


def repository_trust(repo_id: str) -> str:
    repo = get_repository(repo_id)
    if repo is None:
        return "unknown"
    return "official" if repo.get("official") else str(repo.get("trust") or "manual")


async def refresh_repository(repo_id: str, *, transport: Any = None, resolver: Any = None) -> dict[str, Any]:
    from nxpkg_trust import trusted_public_pems

    repos = load_repositories()
    repo = next((r for r in repos if r.get("id") == repo_id), None)
    if repo is None or repo.get("official"):
        raise ValueError("repository_not_refreshable")
    try:
        raw = await fetch_bytes(str(repo["url"]), MAX_INDEX_BYTES, transport=transport, resolver=resolver, accept="application/json")
        verified = verify_index(parse_index(raw), trusted_public_pems())
    except (FetchError, IndexInvalid) as exc:
        raise ValueError(str(exc)) from exc
    payload = verified["payload"]
    previous = int(repo.get("sequence") or 0)
    if int(payload["sequence"]) < previous:
        raise ValueError("index_rollback_rejected")
    if repo.get("signer") and verified["fingerprint"] and repo["signer"] != verified["fingerprint"] and verified["trust"] != "trusted":
        raise ValueError("index_signer_changed")

    packages: list[dict[str, Any]] = []
    for pkg in payload["packages"][:MAX_PACKAGES_PER_REPOSITORY]:
        if not isinstance(pkg, dict):
            continue
        normalized = _normalize_package(repo_id, pkg, str(repo.get("name", "")))
        if normalized is None:
            continue
        if normalized["install_url"] and not normalized["checksum"]:
            continue
        packages.append(normalized)

    repo.update({
        "trust": verified["trust"],
        "signer": verified["fingerprint"],
        "sequence": int(payload["sequence"]),
        "refreshed_at": time.time(),
        "packages": packages,
        "packages_count": len(packages),
    })
    save_repositories(repos)
    return repo
