import json
import secrets
import time
from pathlib import Path
from typing import Any, Dict, List

from server.features.agent_tools.native_bin import NativeFailure, run_json_binary
from server.features.outbound_approvals.models import Channel
from server.features.outbound_approvals.service import request_approval

BUILD_TIMEOUT_SECONDS = 20.0
MAX_SITE_JSON_BYTES = 400 * 1024


class SiteFailure(Exception):
    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


def new_site_dir(data_dir: str) -> Path:
    root = Path(data_dir).resolve() / "sites"
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    if root.is_symlink() or not root.is_dir():
        raise SiteFailure("site.storage_unsafe")
    target = root / f"{time.strftime('%Y%m%d-%H%M%S')}-{secrets.token_hex(4)}"
    target.mkdir(mode=0o700)
    return target


def _files(reply: Dict[str, Any]) -> List[Dict[str, Any]]:
    files = reply.get("files")
    if not isinstance(files, list) or not files:
        raise SiteFailure("site.reply_malformed")
    for entry in files:
        if not isinstance(entry, dict) or not isinstance(entry.get("name"), str) or not isinstance(entry.get("bytes"), int):
            raise SiteFailure("site.reply_malformed")
    return files


async def build_site(binary: str, data_dir: str, site: Dict[str, Any]) -> Dict[str, Any]:
    payload = json.dumps(site, ensure_ascii=False)
    if len(payload.encode("utf-8")) > MAX_SITE_JSON_BYTES:
        raise SiteFailure("site.too_large")
    target = new_site_dir(data_dir)
    job = json.dumps({"site": site, "out_dir": str(target)}).encode("utf-8")
    try:
        reply = await run_json_binary(binary, job, BUILD_TIMEOUT_SECONDS)
    except NativeFailure as failure:
        for leftover in target.iterdir():
            leftover.unlink()
        target.rmdir()
        raise SiteFailure(failure.code)
    files = _files(reply)
    for entry in files:
        path = target / entry["name"]
        if path.parent != target or path.is_symlink() or not path.is_file():
            raise SiteFailure("site.output_unsafe")
    return {
        "site_dir": str(target),
        "site_id": target.name,
        "entry": str(target / "index.html"),
        "files": files,
        "pages": reply.get("pages", []),
        "csp": reply.get("csp", ""),
    }


def ask_publication(built: Dict[str, Any], site: Dict[str, Any]) -> Dict[str, Any]:
    target = str(site.get("base_url") or "").strip() or "sito-locale"
    summary = f"Pubblicare il sito «{str(site.get('title', ''))[:80]}» ({len(built['files'])} file)"
    payload = {"site_id": built["site_id"], "files": [f["name"] for f in built["files"]]}
    return request_approval(Channel.SITE_PUBLISH, target, summary, payload)


def failure_result(code: str) -> Dict[str, Any]:
    return {"status": "error", "performed": False, "error": code, "hint": hint(code)}


def hint(code: str) -> str:
    if code == "native.binary_missing":
        return "Il costruttore di siti non è installato: esegui il passo di installazione dei componenti nativi."
    if code.startswith("site.error.invalid."):
        return f"La descrizione del sito non è valida nel campo «{code.removeprefix('site.error.invalid.')}»."
    if code == "site.error.malformed":
        return "La descrizione del sito non rispetta lo schema: controlla i campi e i tipi di blocco."
    return "Costruzione del sito non riuscita."

