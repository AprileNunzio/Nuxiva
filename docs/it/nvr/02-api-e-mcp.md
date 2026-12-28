# NVR Argo 02: API e MCP

Il nucleo non conosce l'interfaccia. Tutto passa da un'API versionata e da MCP, così Argo è testabile, scriptabile e pilotabile da agenti, con gli stessi principi dell'API di Solar (`docs/it/solar/02-api-e-mcp.md`).

## 1. Regole comuni
- Prefisso `/api/nvr/v2`; le rotte v1 attuali (`/api/nvr/recordings`, `timeline`, `seek`, `play`, `pin`, `markers`, `transcript`) restano funzionanti finché la v2 non le sostituisce, con avviso di deprecazione.
- Solo HTTPS o canale locale; ruolo richiesto per ogni metodo; intestazione anti-CSRF già in uso; `deny_unknown_fields`; limiti di dimensione, profondità JSON, frequenza per client e durata per richiesta.
- Identificativi solo `[A-Za-z0-9_-]{1,64}`; tempi in millisecondi UTC; intervalli massimi per query.
- Errori sempre come codice stabile (`nvr.camera.unknown`, `nvr.range.too_large`, `nvr.consent.required`) tradotto lato interfaccia; mai testo libero né dettagli interni.
- Paginazione a cursore opaco firmato; nessun elenco senza limite.
- Ruoli: `viewer` (diretta e riproduzione delle telecamere assegnate), `operator` (PTZ, armamento, fissa/cancella), `admin` (configurazione, chiavi, esportazione), `agent` (scope ridotto concesso con consenso).

## 2. REST v2
| Area | Metodo e percorso | Descrizione |
|---|---|---|
| Telecamere | `GET /cameras`, `GET /cameras/{id}`, `PUT /cameras/{id}/settings` | stato, flussi, capacità, impostazioni |
| Salute | `GET /health`, `GET /cameras/{id}/health` | flussi, disco, orologio, carico IA, provider attivo |
| Eventi | `GET /events`, `GET /events/{id}`, `POST /events/{id}/pin`, `DELETE /events/{id}` | filtri per tempo, etichetta, zona, telecamera, punteggio |
| Miniature | `GET /events/{id}/thumb` | blob cifrato, decifrato solo con sessione sbloccata |
| Riproduzione | `GET /cameras/{id}/timeline`, `seek`, `play` | come v1, con intervalli HTTP |
| Clip | `GET /events/{id}/clip` | clip montata, a flusso |
| Diretta | `POST /cameras/{id}/live/offer` | scambio WebRTC; `GET /cameras/{id}/live/hls` per LL-HLS |
| Ricerca | `POST /search` | testo e/o immagine di esempio, filtri, limite |
| Regole | `GET/PUT /rules`, `POST /rules/test` | regole di scena con prova a secco |
| Armamento | `GET/PUT /arming` | modalità disarmato, casa, fuori, notte |
| PTZ | `POST /cameras/{id}/ptz` | movimenti, preset, auto-inseguimento |
| Conservazione | `GET/PUT /retention`, `GET /retention/plan` | politica e piano simulato |
| Modelli | `GET /models`, `POST /models/{id}/activate` | schede, stato, attivazione con verifica |
| Esportazione | `POST /exports`, `GET /exports/{id}`, `GET /exports/{id}/verify` | pacchetto prova firmato |
| Privacy | `GET /privacy`, `POST /privacy/erase`, `POST /privacy/export` | stanze private, consensi, cancellazione e portabilità |
| Audit | `GET /audit`, `GET /audit/verify` | catena di hash |

## 3. Eventi in tempo reale
Flusso SSE/WebSocket autenticato con numero d'ordine e ripresa dall'ultimo visto. Argomenti: `event.new`, `event.update`, `event.end`, `camera.state`, `health.alert`, `retention.evicted`, `model.switched`, `consent.request`. Ogni messaggio ha dimensione massima e non contiene mai credenziali né URL con segreti.

## 4. Integrazioni in uscita
- **MQTT** (`nvr-notify`): argomenti per telecamera e per evento, scoperta automatica per Home Assistant, TLS obbligatorio con certificato verificato, credenziali nel vault, nessun contenuto video sull'argomento (solo riferimento).
- **Webhook**: firmati con HMAC e timestamp, rifiuto di risposte tardive e ripetute, destinazioni solo su elenco consentito (guardia SSRF di `netguard`).
- **Push**: miniatura cifrata end-to-end verso l'app di Nuxiva; per canali esterni solo testo senza immagine, salvo consenso.
- **ONVIF in ingresso**: eventi di movimento e analisi della telecamera diventano segnali per il cancello, mai eventi finali da soli.
- **MQTT in ingresso** (esistente): motori NVR esterni restano supportati come origine `mqtt`, con punteggio e zona validati.

## 5. MCP
Argo è server MCP, riusando `mcp-core` (hub, rete protetta, audit a catena, limiti). Strumenti, con livello di rischio e consenso:
| Strumento | Rischio | Consenso |
|---|---|---|
| `nvr.status`, `nvr.health` | basso | no |
| `nvr.cameras.list` | basso | no |
| `nvr.events.search` (testo, tempo, etichetta, zona) | medio: dati personali | solo per lo scope concesso; risposte senza immagini |
| `nvr.events.get` (metadati) | medio | come sopra |
| `nvr.snapshot` (miniatura di un evento) | alto | una volta o per sessione |
| `nvr.live.look` (fotogramma ora) | alto | una volta, mai su stanze private |
| `nvr.clip.export` | alto | sempre, con destinazione indicata |
| `nvr.ptz.move` | medio | per sessione |
| `nvr.arming.set` | alto | sempre se si disarma |
| `nvr.rules.test`, `nvr.rules.set` | medio / alto | `set` sempre |
| `nvr.retention.plan` (simulazione) | basso | no |
| `nvr.retention.apply`, `nvr.privacy.erase` | critico | sempre, con riepilogo di ciò che verrà perso |
| `nvr.models.activate` | critico | sempre |
Le risposte degli strumenti non contengono mai chiavi, URL con credenziali né percorsi interni. I client MCP esterni partono senza permessi e ottengono scope ridotto solo dopo consenso dell'utente. Ogni chiamata finisce nel registro di audit con esito e consenso usato.

## 6. Compatibilità
Le versioni dei contratti sono nel campo `api_version` dell'handshake. Una versione nuova può solo aggiungere campi opzionali e metodi; rimuovere o cambiare significato richiede una nuova versione maggiore con migrazione documentata.
