# Solar 04: esecuzione, agenti e lavoro in background

## 1. Esecuzione (`solar-exec`)
Porta `ExecBackend`: `spawn(spec) -> Handle`, con `spec` = capacità tipizzata, cartella di lavoro dentro il progetto, limiti, ambiente esplicito. Flusso unico:
1. Il chiamante (utente, agente, MCP) crea una `ExecRequest`.
2. Il guardiano la trasforma in capacità, valuta rischio e concessioni, eventualmente chiede il consenso.
3. Il backend scelto dal livello di sandbox avvia il processo e restituisce un `Handle` con flussi stdout/stderr limitati (1 MiB in memoria, il resto su file di log del progetto).
4. Il monitor applica tempo, memoria e processi; alla scadenza termina l'intero Job Object.
5. L'esito entra nell'audit e nel diario dei lavori.
Interpreti riconosciuti: Python (venv per progetto), PowerShell (`-NoProfile -NonInteractive`, `ConstrainedLanguage` in sandbox), `cmd`, shell WSL, Node, Rust, .NET. Gli script sono passati come file nel progetto, mai con `-Command` costruito da testo dell'agente. Le righe di shell sono ammesse solo come capacità `RunShell` (rischio Critical).

### Installazioni
`InstallPackage` accetta solo gestori noti (winget con manifest, pip, npm, cargo, nuget) con nome, versione e, dove disponibile, hash esatti. Si installa nell'ambiente del progetto (venv, `node_modules`, `CARGO_HOME` locale) e, solo se non è possibile, a livello di sistema con consenso Critical. Un registro `toolchains.lock` nel progetto rende riproducibili le installazioni.

## 2. Lavori in background (`solar-jobs`)
Basato su `taskq-core` (`Engine`, `Executor`, `FileJournal`, annullamento, budget) già testato.
- **Stati**: `queued`, `waiting_consent`, `running`, `paused`, `succeeded`, `failed`, `cancelled`, `expired`.
- **Persistenza**: ogni transizione nel diario; all'avvio il diario è riletto e i lavori `running` diventano `paused` con motivo `restart`, mai rieseguiti senza conferma se hanno effetti.
- **Background reale**: Solar continua a lavorare a finestra chiusa grazie a un processo servizio per utente (`NuxivaSolar.exe --daemon`, avviato da attività pianificata all'accesso, non servizio di sistema, nessun privilegio). La finestra si collega via API.
- **Consensi in background**: un lavoro che richiede consenso passa a `waiting_consent`, invia una notifica di Windows con i dettagli e attende fino a scadenza; non procede mai in autonomia oltre la concessione.
- **Risorse**: classi di lavoro (interattivo, normale, notturno), un limite di parallelismo per classe e per progetto, pausa automatica con batteria scarica o gioco a schermo intero.
- **Notifiche**: toast alla fine, con collegamento al risultato; riepilogo giornaliero opzionale.

## 3. Agenti e orchestratori (`solar-agents`)
- **Agente**: ruolo, istruzioni, strumenti ammessi (sottoinsieme di capacità e server MCP), modello, budget (token, tempo, costi, numero di azioni). Definito da un file `agent.toml` nel progetto o dal catalogo di Solar.
- **Orchestratore**: genera un piano a passi con dipendenze (`plan.json`), lo mostra all'utente per approvazione quando contiene capacità Files o Critical, poi assegna i passi ad agenti figli in parallelo secondo il grafo. Ogni passo ha criteri di successo verificabili (test, comando, controllo file).
- **Ciclo**: pensa, propone azione tipizzata, il guardiano la valuta, esecuzione, osservazione, riflessione. Limiti duri su iterazioni, azioni e tempo; rilevamento di cicli ripetuti; richiesta di aiuto all'utente quando bloccato.
- **Memoria**: per progetto, cifrata, con riassunti e indice dei file (`project-dossier`, `knowledge-core`); nessuna memoria condivisa tra progetti senza azione esplicita.
- **Isolamento**: un agente vede solo la cartella del progetto e gli strumenti ammessi; sub-agenti ereditano un sottoinsieme, mai di più.
- **Verifica**: un agente critico separato rilegge diff e risultati dei test prima di dichiarare completato un passo (`reason-eval`, `mcp-core::Critic` come punti di partenza).
- **Modelli**: porta `ModelClient` con provider locale e remoto; scelta per progetto; fallback ordinato; tutti i prompt ed esiti nel registro locale cifrato per riproducibilità.

## 4. Integrazione con software Windows (`solar-bridge`, `solar-winsys`)
1. **Connettori di `app-bridge`** per AutoCAD, ArchiCAD, Blender, FreeCAD, Godot, FFmpeg: catalogo chiuso di operazioni, concessioni di cartella per progetto, nessuna riga di comando libera.
2. **COM e automazione** (AutoCAD COM, Office) tramite processo ausiliario in sandbox con handle limitato.
3. **UI Automation** per software senza API: lettura dell'albero degli elementi e azioni su elementi nominati, mai coordinate cieche; sempre con consenso per applicazione e indicatore visibile.
4. **File di scambio**: DXF, DWG, IFC, GLTF, STEP, FBX, OBJ nella cartella del progetto; validazione di formato prima dell'apertura nelle applicazioni.
Ogni nuovo connettore dichiara operazioni, formati, permessi e comportamento in caso di applicazione assente, e ha un test con il programma sostituito da un finto.
