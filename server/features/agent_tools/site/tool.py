import logging
from typing import Any, Dict

from server.config.env import settings
from server.core.scanner.base import DiscoveryManifest
from server.features.agent_tools.base import BaseAgentTool
from server.features.agent_tools.site.builder import SiteFailure, ask_publication, build_site, failure_result

logger = logging.getLogger("nuxiva.tool.site")

SITE_SCHEMA = {
    "type": "object",
    "description": (
        "Sito statico: title, lang (it), description, base_url (https), theme {accent: #RRGGBB, mode: light|dark}, footer, "
        "pages [{slug (index obbligatoria, minuscole e trattini), title, nav, blocks [...]}]. Blocchi con kind: "
        "hero {heading, text, action {label, href}}, text {heading, paragraphs[]}, features {heading, items [{title, text}]}, "
        "gallery {heading, images [{src: assets/nome.webp o https, alt}]}, faq {heading, items [{title, text}]}, "
        "pricing {heading, plans [{name, price, features[], action}]}, quote {text, author}, contact {heading, email, phone, address}. "
        "Link ammessi: pagina.html, #s0, https://, mailto:, tel:."
    ),
}


async def make_site(site: Dict[str, Any], publish: bool = False) -> Dict[str, Any]:
    if not isinstance(site, dict):
        return failure_result("site.not_object")
    try:
        built = await build_site(settings.NUXIVA_SITE_BIN, settings.DATA_DIR, site)
    except SiteFailure as failure:
        logger.warning("Site build failed: %s", failure.code)
        return failure_result(failure.code)
    result: Dict[str, Any] = {"status": "success", "performed": True, "published": False, **built}
    if publish:
        result["publication"] = ask_publication(built, site)
    return result


class SiteBuilderTool(BaseAgentTool):
    @property
    def manifest(self) -> DiscoveryManifest:
        return DiscoveryManifest(
            id="build_site",
            name="Site Builder",
            category="tool",
            description=(
                "Costruisce in locale un sito statico sicuro (HTML e CSS, nessuno script, CSP rigida) da una descrizione JSON. "
                "La pubblicazione online avviene solo dopo l'approvazione di un amministratore."
            ),
            icon="🌐",
            parameters={
                "type": "object",
                "properties": {
                    "site": SITE_SCHEMA,
                    "publish": {"type": "boolean", "description": "Chiede l'approvazione per pubblicare il sito costruito."},
                },
                "required": ["site"],
            },
            metadata={"alias": "sito"},
        )

    async def execute(self, site: Dict[str, Any], publish: bool = False, **kwargs: Any) -> Dict[str, Any]:
        return await make_site(site, bool(publish))
