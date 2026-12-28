# Solar 01: moduli, confini e contratti

Questo documento fissa ciò che non deve cambiare dopo la fase 1. Ogni punto qui sotto è una decisione chiusa, cambiabile solo con un nuovo ADR.

## 1. Decisioni chiuse
| # | Decisione | Motivo |
|---|---|---|
| D1 | Nucleo in Rust, workspace `solar/` separato da `native/` | Il workspace nativo non può includere membri fuori dalla sua cartella; Solar ha cicli di rilascio propri |
| D2 | Guscio grafico con Slint, traduzioni con `@tr` e chiavi `solar.*` | Layout responsive nativo, nessuna parte web, accessibilità tramite UI Automation su Windows |
| D3 | Un solo installer e un solo punto d'ingresso `Nuxiva.exe` con le modalità Chat volante e Solar. La chat volante Python resta processo figlio gestito finché non è portata in Rust | Una sola installazione, nessuna regressione per chi usa già la chat volante |
| D4 | Nucleo senza interfaccia: ogni capacità è raggiungibile da API locale e da MCP; la finestra è solo un client | Si può testare tutto senza finestra, e terzi o agenti possono pilotare Solar |
| D5 | Codice `unsafe` ammesso solo in `solar-winsys`, con `unsafe_code = "deny"` e permessi puntuali, ogni blocco con test | Un solo posto da auditare per Win32 (token, Job Object, DPAPI) |
| D6 | Ogni dato persistente ha `schema_version` e migrazione in avanti; nessuna modifica distruttiva dei formati | Evitare di tornare indietro |
| D7 | Ogni crate espone un trait (porta) per ciò che tocca il mondo esterno: tempo, entropia, file, processi, rete, finestra | Test deterministici e adattatori sostituibili |
| D9 | Ogni utente Windows ha la propria installazione logica di Nuxiva e di Solar, indipendente e legata al suo account: dati sotto `%LOCALAPPDATA%` dell'utente, chiave sigillata con DPAPI per utente, pipe e demone per SID, nessun dato condiviso tra account | Isolamento tra utenti dello stesso PC |
| D8 | Nessun segreto in chiaro su disco, nei log o nei messaggi di errore | Zero-trust |

Conseguenze di D9: l'installer installa i file del programma una sola volta (cartella di programma) ma ogni utente al primo avvio crea il proprio profilo, la propria chiave e il proprio demone; nessun servizio di sistema; gli aggiornamenti sono per macchina, i dati restano per utente; un amministratore non può leggere i dati di un altro utente tramite Solar; la cancellazione del profilo di un utente elimina solo i suoi dati.

## 2. Crate e dipendenze
```
domain  <-  vault  <-  chat
   ^          ^
   |          +----  guard (usa audit di mcp-core)
   +-- projects
   +-- templates
   +-- jobs  (usa taskq-core)
   +-- exec  (porta ExecBackend; adattatori in winsys)
   +-- agents (porta ModelClient; usa llm-client)
   +-- bridge (adattatore di app-bridge)
   +-- api   (casi d'uso + trasporto locale)
   +-- mcp   (server e client MCP)
   +-- winsys (Win32: token, Job Object, DPAPI, UI Automation)
   +-- shell  (Slint, dipende solo da api)
```
Regole verificate in CI con `cargo deny` e un test che legge i `Cargo.toml`: `domain` non dipende da altri crate Solar; `shell` dipende solo da `api`; solo `winsys` usa `windows`; solo `exec`, `bridge` e `winsys` creano processi.

## 3. Porte principali (trait)
| Porta | Definita in | Adattatori |
|---|---|---|
| `Clock`, `Entropy` | domain | `solar-system`, finti nei test |
| `KeySource` | vault | DPAPI (winsys), passphrase con Argon2id, statica nei test |
| `Storage` (file del progetto) | projects | disco confinato, memoria nei test |
| `ConsentPrompt` | guard | finestra Slint, API remota, risposta scriptata nei test |
| `AuditSink` | guard (mcp-core) | file a catena di hash, memoria |
| `ExecBackend` | exec | `JobObjectBackend`, `AppContainerBackend`, `DirectBackend`, `FakeBackend` |
| `ModelClient` | agents | `llm-client`, modello locale, finto con risposte registrate |
| `AppConnector` | bridge | `app-bridge` (AutoCAD, ArchiCAD, Blender, FreeCAD, Godot, FFmpeg) |
| `Notifier` | jobs | toast di Windows, API, silenzioso |

## 4. Dati su disco
```
%LOCALAPPDATA%\Nuxiva\Solar\
  config.json            impostazioni, versione schema, lingua, modalità predefinita
  keys\                  chiave di dati sigillata (DPAPI), mai in chiaro
  audit\YYYY-MM.nxa      registro a catena di hash, cifrato
  jobs\journal.nxj       diario dei lavori (taskq-core FileJournal)
  projects\<slug>-<id8>\
    project.json         manifest del progetto (modalità, profilo, concessioni)
    files\               unica cartella visibile al sandbox
    chats\<id>.nxc       conversazioni cifrate, frame con catena di hash
    .solar\              stato interno: memoria, venv, cache, log dei lavori
```
La cartella dei progetti è configurabile (disco secondario). Il formato dei frame `.nxc` è già in produzione nella fase 1: intestazione, poi messaggi, con AAD legato a progetto, conversazione, numero d'ordine e hash del frame precedente.

## 5. Errori
Un solo tipo `SolarError { kind, key, detail }` in `domain`. `kind` decide il comportamento (ritentabile, da mostrare, fatale), `key` è la chiave i18n `solar.error.*`, `detail` va solo nei log locali. Nessun crate usa `unwrap`, `expect`, `panic` o indicizzazione non controllata (lint del workspace). Il gestore globale vive in `api`: converte ogni errore in un evento con chiave i18n e correlazione, lo scrive nell'audit se rilevante e non lo nasconde mai. I `catch` equivalenti (`Result` gestito) esistono solo negli adattatori di I/O, rete e processi.

## 6. i18n
Il nucleo emette solo chiavi. Lingue iniziali: it, en, fr, es, con `it` come riferimento. Un test controlla che ogni chiave usata nel codice esista in tutti i cataloghi e che nessun catalogo abbia chiavi orfane. I messaggi dell'agente seguono la lingua della conversazione, non quella dell'interfaccia.

## 7. Versioni e compatibilità
- Contratti API e MCP con versione semantica nel campo `api_version`; aggiunte compatibili in avanti, rimozioni solo dopo due minori.
- Ogni formato su disco ha `schema_version` e un test di migrazione con file reali di versioni precedenti, conservati in `solar/fixtures/`.
- Il guscio rifiuta di partire con un nucleo di versione maggiore diversa e mostra la chiave `solar.error.version_mismatch`.
