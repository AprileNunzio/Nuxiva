from agenti.agent.registry import tool
from agenti.serverops import service
from agenti.serverops.agent import agent


@tool("serverops_describe", "descrive le capacità del modulo server remoti", {}, agent="serverops")
async def serverops_describe() -> dict:
    return agent.describe()


@tool("serverops_credentials", "elenca le credenziali del deposito cifrato (solo scadenza, utilizzi residui e stato, mai i segreti)", {}, agent="serverops")
async def serverops_credentials() -> dict:
    return {"items": service.credentials()}


@tool("serverops_hosts", "elenca i server con impronta fissata", {}, agent="serverops")
async def serverops_hosts() -> dict:
    return {"items": service.pinned_hosts()}


@tool("serverops_revoke", "revoca subito una credenziale del deposito", {"id": "identificativo della credenziale"}, agent="serverops", confirm=False)
async def serverops_revoke(id: str) -> dict:
    service.revoke(id)
    return {"ok": True}
