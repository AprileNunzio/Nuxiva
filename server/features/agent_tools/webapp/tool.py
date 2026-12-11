import json
import logging
import secrets
import time
from pathlib import Path
from typing import Any, Dict

from server.config.env import settings
from server.core.scanner.base import DiscoveryManifest
from server.features.agent_tools.base import BaseAgentTool
from server.features.agent_tools.native_bin import NativeFailure, run_json_binary
from server.features.agent_tools.site.builder import hint
from server.features.agent_tools.site.tool import SITE_SCHEMA
from server.features.outbound_approvals.models import Channel
from server.features.outbound_approvals.service import request_approval

logger = logging.getLogger("nuxiva.tool.webapp")

STACKS = ("react_ts", "php", "python", "rust", "java")
TIMEOUT_SECONDS = 30.0
NEXT_STEPS = {
    "react_ts": "npm install && npm run build",
    "php": "sh tests/smoke.sh",
    "python": "pip install -r requirements-dev.txt && pytest -q",
    "rust": "cargo test",
    "java": "mvn -B test",
}


def _target(data_dir: str) -> Path:
    root = Path(data_dir).resolve() / "webapps"
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    if root.is_symlink() or not root.is_dir():
        raise NativeFailure("webapp.storage_unsafe")
    target = root / f"{time.strftime('%Y%m%d-%H%M%S')}-{secrets.token_hex(4)}"
    target.mkdir(mode=0o700)
    return target


def _clean(target: Path) -> None:
    for path in sorted(target.rglob("*"), key=lambda p: len(p.parts), reverse=True):
        if path.is_dir() and not path.is_symlink():
            path.rmdir()
        else:
            path.unlink()
    target.rmdir()


HINTS = {
    "native.binary_missing": "Il generatore di applicazioni web non è installato: esegui il passo di installazione dei componenti nativi.",
    "webapp.error.invalid.name": "Il nome del progetto deve usare solo minuscole, cifre e trattini.",
    "webapp.error.invalid.stack": "Linguaggio non supportato: scegli tra react_ts, php, python, rust e java.",
}


def _failure(code: str) -> Dict[str, Any]:
    text = HINTS.get(code) or (hint(code) if code.startswith("site.") else "Generazione del progetto non riuscita.")
    return {"status": "error", "performed": False, "error": code, "hint": text}


async def make_webapp(name: str, stack: str, site: Dict[str, Any], publish: bool = False) -> Dict[str, Any]:
    if stack not in STACKS:
        return _failure("webapp.error.invalid.stack")
    if not isinstance(site, dict):
        return _failure("site.not_object")
    try:
        target = _target(settings.DATA_DIR)
    except (NativeFailure, OSError) as failure:
        return _failure(getattr(failure, "code", "webapp.storage_unsafe"))
    job = json.dumps({"project": {"name": name, "stack": stack, "site": site}, "out_dir": str(target)}).encode("utf-8")
    try:
        reply = await run_json_binary(settings.NUXIVA_WEBAPP_BIN, job, TIMEOUT_SECONDS)
    except NativeFailure as failure:
        logger.warning("Webapp generation failed: %s", failure.code)
        _clean(target)
        return _failure(failure.code)
    files = reply.get("files") if isinstance(reply.get("files"), list) else []
    result: Dict[str, Any] = {
        "status": "success",
        "performed": True,
        "published": False,
        "compiled": False,
        "project_dir": str(target),
        "project_id": target.name,
        "stack": stack,
        "label": reply.get("label", ""),
        "files": [f.get("path") for f in files if isinstance(f, dict)],
        "next_step": NEXT_STEPS[stack],
    }
    if publish:
        summary = f"Pubblicare l'applicazione «{name[:48]}» ({result['label']})"
        target_url = str(site.get("base_url") or "").strip() or "applicazione-locale"
        result["publication"] = request_approval(Channel.SITE_PUBLISH, target_url, summary, {"project_id": target.name, "stack": stack})
    return result


class WebappBuilderTool(BaseAgentTool):
    @property
    def manifest(self) -> DiscoveryManifest:
        return DiscoveryManifest(
            id="build_webapp",
            name="Web App Builder",
            category="tool",
            description=(
                "Genera un progetto web completo e professionale da una descrizione: React con TSX, PHP 8.3, Python FastAPI, "
                "Rust axum o Java 21 con Javalin, con intestazioni di sicurezza, API di contatto validata, test e Dockerfile senza root. "
                "La pubblicazione online avviene solo dopo l'approvazione di un amministratore."
            ),
            icon="🧩",
            parameters={
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "Nome del progetto: minuscole, cifre e trattini."},
                    "stack": {"type": "string", "enum": list(STACKS)},
                    "site": SITE_SCHEMA,
                    "publish": {"type": "boolean", "description": "Chiede l'approvazione per pubblicare il progetto."},
                },
                "required": ["name", "stack", "site"],
            },
            metadata={"alias": "webapp"},
        )

    async def execute(self, name: str, stack: str, site: Dict[str, Any], publish: bool = False, **kwargs: Any) -> Dict[str, Any]:
        return await make_webapp(str(name), str(stack), site, bool(publish))
