from __future__ import annotations

import logging
import psutil
from typing import Any

import packages

from agenti.store.catalog import find_item, get_catalog_with_status
from agenti.store.repositories import (
    find_custom_package,
    get_custom_packages,
    set_custom_package_installed,
)
from agenti.store.sandbox_bridge import build_sandbox_profile_for_package
from settings import apply_config

log = logging.getLogger("nuxiva.store")


class StoreManagerService:
    @staticmethod
    def list_all() -> list[dict[str, Any]]:
        official = get_catalog_with_status()
        custom = get_custom_packages()
        return official + custom

    @staticmethod
    def verify_resource_budget(item_id: str, force: bool = False) -> tuple[bool, str]:
        item = find_item(item_id)
        size_gb = item.size_gb if item else None
        if item is None:
            custom_pkg = find_custom_package(item_id)
            if custom_pkg:
                size_gb = float(custom_pkg.get("size_gb", 0.5))
            else:
                return False, "package_not_found"

        disk_free_gb = psutil.disk_usage("/").free / (1024**3)
        if disk_free_gb < size_gb * 1.25:
            return False, "insufficient_disk_space"

        mem_total_gb = psutil.virtual_memory().total / (1024**3)
        if size_gb >= 5.0 and mem_total_gb < 7.5:
            if not force:
                return False, "insufficient_memory"

        return True, "ok"

    @classmethod
    async def _install_custom_archive(cls, pkg: dict[str, Any], item_id: str, accept_risk: bool) -> dict[str, Any]:
        import hashlib
        import tempfile
        from pathlib import Path

        from agenti.store.repositories import repository_trust
        from agenti.store.safe_fetch import FetchError, fetch_bytes
        from nxpkg import MAX_PACKAGE_BYTES, NxpkgError, install_nxpkg, verify_nxpkg

        trust = repository_trust(item_id.split(":", 1)[0])
        if trust not in ("official", "trusted") and not accept_risk:
            return {"ok": False, "error": "risk_confirmation_required", "trust": trust}
        expected = str(pkg.get("checksum") or "").lower().removeprefix("sha256:")
        if not expected:
            return {"ok": False, "error": "checksum_required"}
        try:
            data = await fetch_bytes(str(pkg["install_url"]), MAX_PACKAGE_BYTES)
        except FetchError as exc:
            return {"ok": False, "error": str(exc)}
        if hashlib.sha256(data).hexdigest() != expected:
            return {"ok": False, "error": "checksum_mismatch"}
        with tempfile.NamedTemporaryFile(suffix=".nxpkg", delete=False) as tmp:
            tmp.write(data)
            tmp_path = Path(tmp.name)
        try:
            info = verify_nxpkg(tmp_path)
            if pkg.get("slot") and info["slot"] != pkg["slot"]:
                return {"ok": False, "error": "slot_mismatch"}
            installed = install_nxpkg(tmp_path)
        except NxpkgError as exc:
            return {"ok": False, "error": str(exc)}
        finally:
            tmp_path.unlink(missing_ok=True)
        return {"ok": True, "algorithm_id": installed["id"], "version": installed["version"], "trust": trust}

    @classmethod
    async def install_package(cls, item_id: str, user: str, force: bool = False, accept_risk: bool = False) -> dict[str, Any]:
        item = find_item(item_id)
        if not item:
            custom_pkg = find_custom_package(item_id)
            if not custom_pkg:
                return {"ok": False, "error": "package_not_found"}
            budget_ok, reason = cls.verify_resource_budget(item_id, force=force)
            if not budget_ok:
                return {"ok": False, "error": reason}
            sandbox_profile = build_sandbox_profile_for_package(custom_pkg)
            if custom_pkg.get("install_url") and custom_pkg.get("slot"):
                archive = await cls._install_custom_archive(custom_pkg, item_id, accept_risk)
                if not archive.get("ok"):
                    return archive
            elif custom_pkg.get("slot"):
                from anatomy_scanner import install_store_algorithm
                install_store_algorithm(custom_pkg)
            set_custom_package_installed(item_id, True)
            return {
                "ok": True,
                "applying": False,
                "id": item_id,
                "custom": True,
                "sandbox": sandbox_profile.to_dict(),
            }

        budget_ok, reason = cls.verify_resource_budget(item_id, force=force)
        if not budget_ok:
            if reason == "insufficient_memory":
                mem_total_gb = round(psutil.virtual_memory().total / (1024**3), 1)
                return {
                    "ok": False,
                    "advisory": True,
                    "can_force": True,
                    "error": "insufficient_memory",
                    "ram_total_gb": mem_total_gb,
                    "recommended_ram_gb": 8.0,
                    "message": (
                        f"Il budget di memoria fisica dell'host ({mem_total_gb} GB rilevati) e inferiore alla soglia consigliata (8.0 GB) "
                        "per garantire la piena fluidita di questo modello neurale in concorrenza con gli altri sottosistemi di Nuxiva OS. "
                        "E possibile autorizzare l'allocazione forzata per consentire l'esecuzione con gestione ottimizzata dello swap."
                    ),
                }
            return {"ok": False, "error": reason}

        updates = packages.request_updates(item.id, True)
        steps = packages.request_steps(item.id)
        try:
            applying = await apply_config(updates, user, steps)
            return {"ok": True, "applying": applying, "id": item_id}
        except Exception as exc:
            log.error("Installazione pacchetto store fallita (%s): %s", item_id, exc)
            return {"ok": False, "error": str(exc)}

    @classmethod
    async def uninstall_package(cls, item_id: str, user: str) -> dict[str, Any]:
        item = find_item(item_id)
        if not item:
            custom_pkg = find_custom_package(item_id)
            if not custom_pkg:
                return {"ok": False, "error": "package_not_found"}
            set_custom_package_installed(item_id, False)
            if custom_pkg.get("slot"):
                from anatomy_scanner import uninstall_store_algorithm
                algo_id = str(custom_pkg.get("algorithm_id") or custom_pkg.get("raw_id") or item_id.split(":")[-1])
                uninstall_store_algorithm(algo_id)
            return {"ok": True, "applying": False, "id": item_id, "custom": True}

        if not item.removable:
            return {"ok": False, "error": "package_not_removable"}

        updates = packages.request_updates(item.id, False)
        steps = packages.request_steps(item.id)
        try:
            applying = await apply_config(updates, user, steps)
            return {"ok": True, "applying": applying, "id": item_id}
        except Exception as exc:
            log.error("Disinstallazione pacchetto store fallita (%s): %s", item_id, exc)
            return {"ok": False, "error": str(exc)}


store_service = StoreManagerService()
