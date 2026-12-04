from agenti.agent.registry import tool
from agenti.serverops import executor, service, ssh, winrm_channel
from agenti.serverops.keystore import audit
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


@tool("serverops_exec", "esegue un comando su un server remoto con una credenziale del deposito (SSH o PowerShell via WinRM); con dry_run mostra solo il piano; le azioni distruttive restano in attesa della conferma della persona",
      {"credential": "identificativo della credenziale", "host": "indirizzo del server", "user": "utente", "command": "comando da eseguire", "port": "porta (22 per ssh, 5986 per winrm)", "dry_run": "vero per mostrare solo il piano", "channel": "ssh o winrm"},
      agent="serverops", confirm=False)
async def serverops_exec(credential: str, host: str, user: str, command: str, port: int = 22, dry_run: bool = False, channel: str = "ssh") -> dict:
    outcome = await executor.execute(credential, host, user, command, port, dry_run=dry_run, channel=channel)
    outcome.pop("token", None)
    return outcome


@tool("serverops_transfer", "carica, scarica o elenca file via SFTP nella cartella di lavoro di Nuxiva",
      {"credential": "identificativo della credenziale", "host": "indirizzo del server", "user": "utente", "action": "put, get o list", "first": "put: file locale; get: file remoto; list: cartella remota", "second": "put: destinazione remota; get: nome locale", "port": "porta (22 se omessa)"},
      agent="serverops", confirm=False)
async def serverops_transfer(credential: str, host: str, user: str, action: str, first: str, second: str = "", port: int = 22) -> dict:
    return await executor.transfer(credential, host, user, action, first, second, port)


@tool("serverops_scan", "legge l'impronta del server senza inviare credenziali, da far fissare alla persona prima del primo uso",
      {"host": "indirizzo del server", "port": "porta", "channel": "ssh o winrm"}, agent="serverops")
async def serverops_scan(host: str, port: int = 22, channel: str = "ssh") -> dict:
    scanner = winrm_channel.scan if channel == "winrm" else ssh.scan
    return {"fingerprint": await scanner(host, port)}


@tool("serverops_pending", "elenca le azioni in attesa di conferma della persona", {}, agent="serverops")
async def serverops_pending() -> dict:
    return {"items": [{k: v for k, v in row.items() if k != "token"} for row in executor.pending()], "mode": executor.mode()}


@tool("serverops_audit", "mostra le ultime azioni registrate sui server", {"limit": "quante voci"}, agent="serverops")
async def serverops_audit(limit: int = 20) -> dict:
    return {"items": audit.entries(limit)}
