import json

from agenti.agent.registry import tool
from agenti.serverops import backup, certcheck, channels, dnscheck, executor, learn, runbook, scriptforge, service, ssh, verify, winrm_channel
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


@tool("serverops_forge", "scrive uno script (python, bash o powershell) e lo verifica in isolamento senza rete; dice con prove se è verificato, mai per ipotesi",
      {"project": "nome del progetto", "kind": "python, bash o powershell", "filename": "nome del file con estensione .py, .sh o .ps1", "content": "contenuto completo dello script", "trial_run": "vero per provare anche l'esecuzione locale (solo python)"},
      agent="serverops", confirm=False)
async def serverops_forge(project: str, kind: str, filename: str, content: str, trial_run: bool = False) -> dict:
    return await scriptforge.forge(project, kind, filename, content, trial_run)


@tool("serverops_deliver", "carica uno script verificato su un server e lo esegue; rifiuta script non verificati; con dry_run mostra solo il piano; le azioni distruttive attendono la conferma della persona",
      {"project": "nome del progetto", "kind": "python, bash o powershell", "filename": "nome del file", "credential": "identificativo della credenziale", "host": "indirizzo del server", "user": "utente", "remote_dir": "cartella remota (/tmp se omessa)", "port": "porta", "channel": "ssh o winrm", "dry_run": "vero per mostrare solo il piano"},
      agent="serverops", confirm=False)
async def serverops_deliver(project: str, kind: str, filename: str, credential: str, host: str, user: str, remote_dir: str = "/tmp", port: int = 22, channel: str = "ssh", dry_run: bool = False) -> dict:
    outcome = await scriptforge.deliver(project, kind, filename, credential, host, user, remote_dir, port, channel, dry_run)
    outcome.pop("token", None)
    return outcome


@tool("serverops_verify", "controlla con prove reali un sito dopo la pubblicazione: raggiungibilità, certificato TLS, scadenza, protocollo, reindirizzamento a https e header di sicurezza; ciò che non è eseguito risulta non eseguito",
      {"url": "indirizzo del sito, per esempio https://esempio.it", "strict_tls": "vero per rifiutare certificati non fidati (predefinito)"}, agent="serverops")
async def serverops_verify(url: str, strict_tls: bool = True) -> dict:
    return await verify.verify_site(url, strict_tls)


@tool("serverops_study", "studia come svolgere un lavoro sul server che Nuxiva non sa ancora fare: cerca fonti, scrive un piano verificato sulle citazioni e lo conserva per le volte successive",
      {"topic": "il lavoro da imparare, senza credenziali", "profile": "disciplina: server_linux, server_windows, trasporti_remoti, web_deploy, dns_tls, database, sicurezza_backup, rete_router, verifica_postdeploy"},
      agent="serverops")
async def serverops_study(topic: str, profile: str = "server_linux") -> dict:
    return await learn.study(topic, profile)


@tool("serverops_playbooks", "elenca i piani già imparati", {}, agent="serverops")
async def serverops_playbooks() -> dict:
    return {"items": learn.playbooks()}


@tool("serverops_ask_team", "chiede aiuto al CEO e agli altri agenti quando manca una competenza", {"question": "la domanda, senza credenziali"}, agent="serverops")
async def serverops_ask_team(question: str) -> dict:
    return learn.ask_team(question)


@tool("serverops_probe", "esamina un dispositivo o server indicato dalla persona e propone il canale migliore (ssh, winrm, api o interfaccia web) da segnali reali, senza inviare credenziali",
      {"host": "indirizzo del dispositivo"}, agent="serverops")
async def serverops_probe(host: str) -> dict:
    return await channels.probe(host)


@tool("serverops_api", "chiama l'interfaccia API HTTPS di un dispositivo (router, server) con una credenziale del deposito e il certificato fissato; con dry_run mostra solo il piano; DELETE attende la conferma",
      {"credential": "identificativo della credenziale (token o password)", "host": "indirizzo", "user": "utente", "method": "GET, POST, PUT, PATCH o DELETE", "path": "percorso che inizia con /", "body": "corpo JSON facoltativo", "port": "porta (443 se omessa)", "dry_run": "vero per mostrare solo il piano"},
      agent="serverops", confirm=False)
async def serverops_api(credential: str, host: str, user: str, method: str, path: str, body: str = "", port: int = 443, dry_run: bool = False) -> dict:
    outcome = await executor.execute(credential, host, user, f"{method.upper()} {path}", port, dry_run=dry_run, channel="api", body=body)
    outcome.pop("token", None)
    return outcome


@tool("serverops_runbook", "esegue una procedura in più passi su un server (comandi e controlli finali) fermandosi al primo passo fallito o in attesa di conferma; con dry_run mostra solo il piano; dà esito verificato solo se ogni passo e ogni controllo sono riusciti",
      {"name": "nome della procedura", "steps": "elenco JSON di passi: {id, kind exec o verify, credential, host, user, command, port, channel, expect {exit, contains, not_contains}} oppure {id, kind verify, url}", "dry_run": "vero per mostrare solo il piano"},
      agent="serverops", confirm=False)
async def serverops_runbook(name: str, steps: str, dry_run: bool = False) -> dict:
    try:
        parsed = json.loads(steps) if isinstance(steps, str) else steps
    except ValueError as exc:
        raise ValueError("remote.runbook.invalid") from exc
    return await runbook.start(name, parsed, dry_run)


@tool("serverops_runbook_status", "mostra lo stato di una procedura in più passi o elenca quelle recenti", {"run_id": "identificativo della procedura, vuoto per l'elenco"}, agent="serverops")
async def serverops_runbook_status(run_id: str = "") -> dict:
    return runbook.get(run_id) if run_id else {"items": runbook.runs()}


@tool("serverops_dns", "controlla con prove reali i record DNS di un dominio su più resolver e dice se la propagazione è completa; ciò che non risponde risulta non eseguito",
      {"domain": "dominio da controllare", "expect": "JSON facoltativo con i valori attesi, per esempio {\"A\": [\"203.0.113.7\"]}", "resolvers": "indirizzi IP dei resolver, facoltativi"}, agent="serverops")
async def serverops_dns(domain: str, expect: str = "", resolvers: str = "") -> dict:
    wanted = json.loads(expect) if expect else None
    chosen = [r.strip() for r in resolvers.split(",") if r.strip()] or None
    return await dnscheck.check_dns(domain, wanted, chosen)


@tool("serverops_cert", "esamina il certificato TLS di un servizio: fiducia della catena, nome, scadenza, chiave, firma e protocollo, con prove reali",
      {"host": "nome del server", "port": "porta (443 se omessa)"}, agent="serverops")
async def serverops_cert(host: str, port: int = 443) -> dict:
    return await certcheck.check_certificate(host, port)


@tool("serverops_tls_script", "scrive e verifica in isolamento lo script che ottiene il certificato per un dominio con certbot (modalità webroot); si carica poi con serverops_deliver",
      {"domain": "dominio", "email": "email di contatto per il certificato", "webroot": "cartella pubblica del sito sul server, per esempio /var/www/html"}, agent="serverops", confirm=False)
async def serverops_tls_script(domain: str, email: str, webroot: str) -> dict:
    content = certcheck.issue_script(domain, email, webroot)
    return await scriptforge.forge("tls", "bash", "issue_cert.sh", content)


@tool("serverops_backup", "crea sul server la copia di cartelle indicate con elenco delle impronte e poi dimostra il ripristino confrontando ogni file estratto con l'originale; riuscito solo se la prova passa; con keep elimina le copie più vecchie e attende la conferma",
      {"credential": "identificativo della credenziale", "host": "indirizzo del server", "user": "utente", "paths": "elenco JSON di cartelle assolute da copiare", "dest": "cartella delle copie sul server (/var/backups/nuxiva se omessa)", "keep": "quante copie tenere, 0 per non eliminare nulla", "port": "porta", "dry_run": "vero per mostrare solo il piano"},
      agent="serverops", confirm=False)
async def serverops_backup(credential: str, host: str, user: str, paths: str, dest: str = "/var/backups/nuxiva", keep: int = 0, port: int = 22, dry_run: bool = False) -> dict:
    try:
        listed = json.loads(paths) if isinstance(paths, str) else paths
    except ValueError as exc:
        raise ValueError("remote.invalid.command") from exc
    return await backup.run(credential, host, user, listed, dest, int(keep), int(port), dry_run)
