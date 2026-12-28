# Solar 03: sicurezza, sandbox e consensi

## 1. Modello di minaccia (STRIDE sintetico)
| Minaccia | Esempio | Contromisura |
|---|---|---|
| Spoofing | Un altro processo dell'utente usa l'API | Pipe con ACL sull'utente, token di sessione, scope per client |
| Tampering | Un agente o un file modifica chat, audit o configurazione | Cifratura autenticata con AAD, catena di hash, verifica all'avvio |
| Repudiation | "Non ho autorizzato io quell'installazione" | Audit append-only a catena, consenso con testo esatto mostrato |
| Information disclosure | Lo script legge `~\.ssh`, i browser, altri progetti | Sandbox con una sola cartella visibile, nessuna variabile d'ambiente ereditata, rete negata |
| Denial of service | Ciclo infinito, fork bomb, riempimento disco | Job Object con limiti di CPU, memoria, processi, tempo; quota disco per progetto |
| Elevation of privilege | Script che tenta UAC o servizi | Token ristretto senza privilegi, livello di integrità basso, niente elevazione |
| Prompt injection | Una pagina o un file dice "esegui questo" | Contenuti esterni sempre marcati come dati; ogni azione con effetti chiede il guardiano a prescindere da chi la propone |
| Supply chain | Pacchetto pip o npm malevolo | Installazione solo in ambienti per progetto, hash fissati, nessun script post-install senza consenso, elenco negato di nomi sospetti |

## 2. Capacità
Un'azione con effetti è sempre un valore tipizzato, mai una stringa libera:
`ReadFile`, `WriteFile`, `DeleteFile`, `RunScript{interprete, file}`, `RunShell{shell, riga}`, `InstallPackage{gestore, nome, versione, hash}`, `NetConnect{host, porta}`, `LaunchApp{eseguibile}`, `Bridge{app, operazione}`, `ClipboardRead`, `ScreenCapture`, `McpCall{server, strumento}`.
Ciascuna ha un rischio (`Info`, `Contained`, `Personal`, `Files`, `Critical`, allineato a `authz-core`) e una regola di consenso:
| Rischio | Esempi | Regola |
|---|---|---|
| Contained | scrivere nella cartella del progetto in sandbox | concessione di progetto, nessuna domanda |
| Personal | rete verso host nuovo, lettura appunti | domanda, concessione per sessione o progetto |
| Files | scrivere fuori progetto, eliminare in blocco | domanda ogni volta, mostra elenco esatto |
| Critical | shell diretta sul PC, installazioni, modifica del sistema, `LaunchApp` | domanda ogni volta, mai concessione permanente, ritardo di conferma di 2 secondi |

## 3. Sandbox su Windows (`solar-winsys`)
Livelli, dal più leggero al più isolato; il guardiano sceglie il più forte disponibile:
1. **Job Object**: limiti di memoria, CPU, numero di processi, tempo; `KILL_ON_JOB_CLOSE`; restrizioni UI (nessun accesso a appunti, desktop, handle di altre finestre).
2. **Token ristretto**: `CreateRestrictedToken` senza privilegi, SID di amministratore disabilitati, livello di integrità basso.
3. **AppContainer**: identità separata senza accesso ai file dell'utente; la cartella `files\` del progetto riceve un ACL esplicito per quel SID; nessuna rete finché non è concessa la capacità di rete, poi solo tramite proxy locale che applica l'elenco degli host.
4. **Opzionale**: Windows Sandbox o una macchina WSL2/Hyper-V dedicata per lavori ad alto rischio, rilevata e proposta, mai obbligatoria.
L'ambiente del processo parte vuoto: solo `PATH` minimo, `TEMP` dentro il progetto, nessuna variabile con segreti. Se un livello richiesto non è disponibile il lavoro **non parte** e l'utente vede la ragione; non c'è degradazione silenziosa a un livello più debole.

## 4. Modalità Diretta
Solo l'utente può attivarla, per progetto, dalla finestra o con conferma a schermo intero; mai da API remota, MCP o agente. Resta attiva per una durata scelta (predefinita 1 ora), con indicatore rosso sempre visibile. Anche in Diretta le capacità Critical chiedono consenso, ogni comando passa dal registro e ogni modifica fuori dal progetto elenca i file toccati.

## 5. Consenso
Il testo mostrato è generato dal guardiano dai campi tipizzati, non dall'agente: comando esatto, cartella di lavoro, cartelle toccate, host, durata, rischio. Le richieste scadono dopo 60 secondi (negate). Una richiesta identica ripetuta oltre 3 volte viene negata automaticamente per evitare la stanchezza da conferme. Le risposte sono firmate nella catena di audit. Una concessione è legata a progetto, capacità e parametri; cambiare un parametro richiede una nuova domanda.

## 6. Segreti
Chiavi API e token in `solar-vault`, sigillati con DPAPI (per utente) con passphrase opzionale Argon2id. Mai passati a processi del sandbox: se uno script ne ha bisogno, il guardiano li inietta tramite un proxy che aggiunge l'intestazione senza esporre il valore. I log e gli errori passano da un filtro che rimuove valori noti e sequenze con aspetto di chiave.

## 7. Catena di fornitura di Solar stessa
Build riproducibile in CI, `cargo audit` e `cargo deny` obbligatori, aggiornamenti firmati con la chiave già in uso per l'installer, verifica del manifest prima di sostituire i file, ripristino automatico alla versione precedente se l'avvio di prova fallisce.

## 8. Cosa non si fa mai
Nessun comando eseguito da stringa libera dell'agente senza passare dal guardiano; nessuna elevazione automatica; nessun file di progetto eseguito all'apertura; nessun segreto in query string, titolo di finestra o crash dump; nessun invio di dati a servizi esterni senza capacità `NetConnect` concessa.
