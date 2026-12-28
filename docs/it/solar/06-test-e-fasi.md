# Solar 06: test locali, rilascio e fasi con criteri di accettazione

## 1. Piramide dei test
| Livello | Strumento | Cosa verifica | Dove gira |
|---|---|---|---|
| Unità | `cargo test` | regole di dominio, confini, cifratura, percorsi | locale e CI su Linux e Windows |
| Proprietà | `proptest` | percorsi mai fuori dalla cartella, round-trip dei formati, mai panico su input arbitrario | locale e CI |
| Fuzzing | `cargo fuzz` (locale e notturno) | decodifica dei frame, API JSON-RPC, manifest dei profili | notturno |
| Contratto | casi d'oro in `solar/fixtures/` | API, MCP, formati su disco e migrazioni | locale e CI |
| Integrazione | backend finti (`FakeBackend`, `FakeModel`, `FakeApp`) | ciclo agente, consensi, lavori, ripresa dopo riavvio | locale e CI |
| Sicurezza Windows | suite `winsys` con processi sonda | il sandbox nega davvero: lettura fuori progetto, rete, scrittura in `%USERPROFILE%`, uscita dal Job Object, elevazione | solo Windows, locale e CI `windows-latest` |
| Interfaccia | Slint con renderer software e istantanee | layout a larghezze 360, 768, 1280 e 1920 px, tutte le lingue, testo lungo, scala del carattere 200% | locale e CI |
| Accettazione | script PowerShell che installa la build e guida i flussi principali | installer, scelta modalità, creazione progetto, chat, script in sandbox, consenso, riavvio | macchina di Nunzio |

## 2. Prove locali (per Nunzio)
Script `solar/scripts/check.ps1` (fase 3 in poi) esegue in sequenza formattazione, clippy con `-D warnings`, test, `cargo audit`, `cargo deny`, suite del sandbox e istantanee dell'interfaccia, e scrive un rapporto in `solar/target/report.md`. Una build di sviluppo `NuxivaSolar-dev.exe` usa una cartella dati separata, così non tocca i progetti reali. Ogni fase termina con un elenco di passi manuali da provare, scritto nel changelog.

Test di isolamento tra utenti (fase 4 e 6): due account Windows di prova non devono poter leggere chiavi, pipe, progetti e audit l'uno dell'altro.

## 3. Regole contro i ripensamenti
1. Ogni fase chiude i propri contratti (trait, formati, metodi API) con test d'oro prima che la fase successiva li usi.
2. Una fase non cambia contratti delle precedenti: li estende con campi opzionali o metodi nuovi.
3. Le scelte di piattaforma restano nell'ADR; cambiarne una richiede un ADR nuovo che indichi la migrazione.
4. Funzioni sperimentali stanno dietro un flag di configurazione e fuori dalla build di rilascio.
5. Nessun file supera 500 righe, nessun commento nel codice, nessun testo visibile fuori dai cataloghi i18n.

## 4. Fasi e accettazione
| Fase | Contenuto | Accettazione |
|---|---|---|
| 1 Fondazione (fatta) | domain, system, vault, projects, chat | 19 test verdi, clippy pulito, CI Windows e Linux |
| 2 Guardiano | `solar-guard`: capacità, consensi, audit a catena (riuso di mcp-core), concessioni | test di tutte le righe della matrice dei rischi, richiesta ripetuta negata, catena manomessa rilevata |
| 3 API e MCP | `solar-api`, `solar-mcp`, gestore globale degli errori, casi d'oro | client di prova esegue tutti i metodi v1; fuzz senza arresti; MCP esterno ottiene negato senza consenso |
| 4 Esecuzione | `solar-winsys`, `solar-exec`: Job Object, token ristretto, AppContainer, Python, PowerShell | suite del sandbox verde su Windows: nessuna lettura fuori progetto, nessuna rete, limiti applicati |
| 5 Guscio | Slint: elenco progetti, chat, file, consensi, barra di stato della modalità, i18n a 4 lingue | istantanee a 4 larghezze, navigazione da tastiera, prova manuale su Windows |
| 6 Installer e modalità | pagina componenti Inno Setup, `Nuxiva.exe` con le due modalità, demone in background | installazione pulita e aggiornamento da versione precedente su Windows 10 e 11 |
| 7 Agenti e background | `solar-agents`, `solar-jobs`, notifiche | un piano multi passo completa un progetto di prova a finestra chiusa e riprende dopo riavvio |
| 8 Software e fabbrica | `solar-bridge`, `solar-templates`, profili sito, database, Windows, Android, ChromeOS, 3D | ogni profilo produce l'artefatto e supera il suo comando `verify` su macchina pulita |
| 9 Rifinitura | prestazioni, accessibilità, documentazione utente, revisione di sicurezza finale | audit esterno dei punti della sezione 8 di `03`, nessun difetto aperto di gravità alta |
