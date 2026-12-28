# Solar 02: API locale e MCP

Il nucleo non conosce la finestra. Tutto passa da un'API locale e da MCP, così Solar è testabile, scriptabile e pilotabile da altri agenti.

## 1. API locale
- **Trasporto**: named pipe di Windows `\\.\pipe\nuxiva-solar-<sid>` con ACL che ammette solo l'utente corrente; su Linux (test) socket Unix con permessi `0600`. Mai una porta TCP in ascolto.
- **Protocollo**: JSON-RPC 2.0 con frame a lunghezza prefissata (massimo 1 MiB), `api_version` nell'handshake, `deny_unknown_fields` su ogni richiesta.
- **Autenticazione**: ogni client presenta un token di sessione di 256 bit generato all'avvio e consegnato al guscio tramite handle ereditato; i client esterni ottengono un token a scope ridotto solo dopo consenso dell'utente.
- **Eventi**: flusso di notifiche JSON-RPC (`chat.delta`, `job.progress`, `consent.request`, `audit.entry`) con numero d'ordine e ripresa dall'ultimo numero visto.
- **Limiti**: velocità per client, dimensione massima del messaggio, profondità massima dei JSON, tempo massimo per richiesta.

### Metodi (v1)
| Area | Metodi |
|---|---|
| Sistema | `system.info`, `system.health`, `system.shutdown` |
| Progetti | `project.create`, `project.list`, `project.get`, `project.set_mode`, `project.archive`, `project.export` |
| File | `fs.list`, `fs.read`, `fs.write`, `fs.mkdir`, `fs.remove`, `fs.search` |
| Chat | `chat.create`, `chat.list`, `chat.load`, `chat.send`, `chat.cancel` |
| Consensi | `consent.pending`, `consent.answer` (una volta, sessione, progetto, nega) |
| Esecuzione | `exec.run`, `exec.status`, `exec.kill`, `exec.logs` |
| Lavori | `job.submit`, `job.list`, `job.get`, `job.cancel`, `job.resume` |
| Agenti | `agent.list`, `agent.start`, `agent.stop`, `agent.plan`, `agent.approve_plan` |
| Software | `bridge.catalog`, `bridge.run` |
| Audit | `audit.tail`, `audit.verify`, `audit.export` |
| Profili | `template.list`, `template.instantiate`, `toolchain.status`, `toolchain.install` |

`fs.*`, `exec.*`, `bridge.*` e `toolchain.install` attraversano sempre il guardiano; non esiste un metodo che lo aggira.

## 2. MCP
Solar è sia server sia client MCP, riusando `mcp-core` (Hub, rete protetta, audit a catena, limiti, backoff).

### Solar come server MCP
Rende disponibili ad altri agenti (Claude Code, Antigravity, altri) gli strumenti `solar.project.*`, `solar.fs.*`, `solar.chat.*`, `solar.job.*`, `solar.exec.run`. Trasporto stdio avviato dall'utente o pipe locale. Ogni chiamata esterna è trattata come non fidata: stesso guardiano, token a scope, consenso richiesto per ciò che ha effetti, rate limit.

### Solar come client MCP
Gli agenti di Solar usano server MCP configurati per progetto (database, browser, GitHub, Figma, ecc.) tramite `Hub`. Ogni server dichiara i permessi (rete, file, segreti) in un manifest; senza consenso non parte. Gli output dei server sono dati non fidati: mai interpretati come istruzioni, passati all'agente in un canale marcato, con rimozione di sequenze di controllo e limiti di dimensione. I segreti dei server stanno nel vault, mai nel file di configurazione del progetto.

## 3. Eventi di audit comuni
`consent.requested`, `consent.answered`, `exec.started`, `exec.finished`, `fs.write`, `net.connect`, `install.requested`, `install.finished`, `bridge.invoked`, `mcp.tool_called`, `agent.plan_approved`, `mode.changed`. Ogni evento ha progetto, attore (utente, agente, client esterno), capacità, esito, hash del precedente.

## 4. Test del contratto
Un file di casi d'oro JSON per metodo (richiesta, risposta, errori) in `solar/fixtures/api/`; lo stesso file è eseguito contro il server reale in CI e contro il client del guscio. Un test di fuzzing invia frame malformati, troppo grandi e annidati: il server non deve mai bloccarsi né rispondere con dati interni.
