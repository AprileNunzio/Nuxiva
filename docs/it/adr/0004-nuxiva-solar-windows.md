**[🇮🇹 Italiano]**

# ADR-0004: Nuxiva Solar, workbench agentico per Windows

- **Stato**: Accettato, fase 1 implementata · **Data**: 2026-12-28

## 1. In parole semplici
La versione Windows di Nuxiva oggi offre la chat volante (l'assistente Python in `client_satellite/windows_assistant`). Nuxiva Solar è una seconda modalità, scelta in fase di installazione, che si affianca alla chat volante: un'applicazione da scrivania, nello stile di Claude e Antigravity, dove si chatta, si creano progetti, si creano e modificano file, si lanciano agenti e orchestratori, si eseguono script Python, shell e PowerShell, si installano gli strumenti che servono e si pilotano programmi come AutoCAD, ArchiCAD e software 3D. Ogni progetto vive in una propria cartella isolata. Il lavoro può proseguire in background. Ogni azione che tocca il PC passa da un guardiano che chiede il consenso esplicito.

## 2. Cosa esiste già e si riusa
| Capacità | Dove | Uso in Solar |
|---|---|---|
| Installer Inno Setup, firma manifesto, aggiornamenti | `client_satellite/windows_assistant/packaging`, `updates` | Pagina componenti con la scelta Chat volante / Solar / entrambe |
| Connettori AutoCAD, ArchiCAD, Blender, FreeCAD, Godot, FFmpeg con workspace a concessioni | `native/crates/app-bridge` | Adattatore `solar-bridge`, nessuna riscrittura |
| Libro dei consensi | `native/crates/consent-core` | Base del consenso esplicito di `solar-guard` |
| Livelli di autorizzazione e politiche | `authz-core`, `policy-engine` | Mappatura rischio azione verso livello |
| Esecutore in sandbox firmato (HMAC) | `harness-sandbox` | Modello per l'esecuzione isolata di script |
| Coda di task, annullamento, scheduler | `taskq-core`, `agency-scheduler` | Lavoro in background |
| Client LLM e router modelli | `llm-client`, `model-router` | Cervello di chat e agenti |
| Agenti, swarm, MCP | `agent-core`, `swarm-core`, `mcp-core` | Orchestratori e strumenti |
| Dossier di progetto | `project-dossier` | Memoria di progetto |
| Generazione siti | `site-forge`, `web-forge`, `client_web` | Template e build dei siti |
| App Android e build APK | `client_apk`, `interfaces/android`, `mobile-ffi` | Scheletri e catena di build Android |

## 3. Decisioni
1. **Linguaggio**: Rust per tutto il nucleo. La finestra Windows è un guscio sottile sopra il nucleo; la scelta della tecnologia del guscio è aperta (sezione 7).
2. **Un solo workspace Solar** in `solar/crates`, aggiunto ai membri di `native/Cargo.toml`. Ogni crate ha una sola responsabilità e nessuno supera 500 righe per file.
3. **Clean Architecture**: dominio puro al centro, casi d'uso sopra, adattatori (file, processi, rete, finestra) ai bordi. Le dipendenze puntano sempre verso il dominio.
4. **Zero-trust**: nessun componente si fida di un altro. Ogni azione con effetti collaterali è una `Capability` tipizzata, valutata da `solar-guard` prima dell'esecuzione, anche se proviene da un agente interno.
5. **Cifratura a riposo**: conversazioni, memorie e segreti sono cifrati con XChaCha20-Poly1305, con dati associati che legano il blob a progetto e conversazione. La chiave è sigillata dal sistema (DPAPI su Windows, nella fase della finestra); nel nucleo è dietro il trait `KeySource`.
6. **Errori**: `Result` tipizzati ovunque, un solo tipo di errore per crate e un gestore globale nel guscio che registra e mostra. I blocchi di cattura esistono solo ai bordi di I/O, rete e processi.
7. **i18n**: il nucleo non contiene testi per l'utente. Emette codici di errore e chiavi di traduzione; le lingue (it, en, fr, es) vivono nei cataloghi del guscio.
8. **Solo branch `beta`**, commit diretti.

## 4. Moduli
```
solar/crates/
  solar-domain    entità e regole pure: identificatori, progetto, messaggio, errori, validazione
  solar-vault     cifratura autenticata, KeySource, zeroizzazione
  solar-projects  registro progetti, cartelle isolate, confinamento dei percorsi, scrittura atomica
  solar-chat      conversazioni cifrate per progetto, append-only
  solar-guard     capacità, livelli di rischio, consensi, audit a catena di hash
  solar-exec      esecuzione di Python, shell, PowerShell, installazioni, dietro il guardiano
  solar-agents    orchestratore, agenti, piani, budget, ciclo di vita
  solar-jobs      lavoro in background, coda, ripresa, notifiche
  solar-templates profili di progetto dichiarativi, toolchain, comandi di build e artefatti
  solar-bridge    adattatore verso app-bridge e verso altri software Windows
  solar-app       composizione dei casi d'uso, gestore globale degli errori, API verso il guscio
  solar-shell     finestra, viste responsive, cataloghi i18n, integrazione installer
```
Regola delle dipendenze: `domain` non dipende da nulla; `vault`, `projects`, `chat`, `guard` dipendono solo da `domain` (e `chat` da `vault`); `exec`, `agents`, `jobs`, `bridge` dipendono dal dominio e dalle porte del guardiano; `app` compone tutto; `shell` dipende solo da `app`.

## 5. Sicurezza di esecuzione
- **Capacità tipizzate**: `ReadFile`, `WriteFile`, `RunScript{interprete}`, `RunShell`, `InstallPackage`, `LaunchApp`, `Network{host}`, `Clipboard`, `Screen`. Niente stringhe libere come comando di sistema: una shell è una capacità distinta, con livello di rischio massimo.
- **Due modalità di esecuzione**, scelte per progetto e mostrate sempre nella barra di stato:
  - *Sandbox* (predefinita): processo figlio in un Job Object con limiti di CPU, memoria e tempo, token a privilegi ridotti (AppContainer o token ristretto), solo la cartella del progetto visibile in lettura e scrittura, rete negata salvo host consentiti. Nessun accesso al resto del PC.
  - *Diretta sul PC*: attivabile solo dall'utente per un progetto, con avviso, durata limitata e consenso per ogni azione ad alto rischio.
- **Consenso esplicito**: ogni capacità non coperta da una concessione attiva produce una richiesta con testo chiaro, comando esatto, cartella e durata. Concessioni possibili: una volta, per la sessione, per il progetto. Le azioni distruttive, le installazioni e l'uso della shell richiedono sempre consenso, mai concessioni permanenti.
- **Installazioni**: solo da sorgenti con hash o firma verificati (winget con manifest, pip con hash fissati), in ambienti isolati per progetto (venv nella cartella del progetto) quando possibile.
- **Audit**: ogni decisione e ogni azione finisce in un registro append-only a catena di hash, cifrato, consultabile dall'utente.
- **Prevenzione OWASP**: nomi di progetto e file sanificati, percorsi confinati con rifiuto di assoluti, `..`, nomi riservati di Windows, flussi alternativi e collegamenti simbolici; limiti di dimensione su ogni ingresso; deserializzazione con `deny_unknown_fields`.
- **Software esterni**: AutoCAD, ArchiCAD e il 3D passano da `app-bridge`, con cartelle concesse al singolo progetto e operazioni elencate in un catalogo chiuso.

## 6. Fabbrica di progetti: ogni contesto
Solar deve creare qualsiasi tipo di progetto. Ogni tipo è un **profilo di progetto** dichiarativo (manifest) con scheletro, toolchain richiesta, comandi di build, test ed esecuzione, anteprima e artefatti prodotti. I comandi passano sempre dal guardiano; le toolchain si installano per progetto in ambienti isolati.
| Profilo | Toolchain | Artefatto | Verifica |
|---|---|---|---|
| Sito web statico e dinamico | Node, Rust, Python | cartella `dist`, anteprima locale su porta effimera | test, Lighthouse, controlli CSP |
| Database | SQLite, PostgreSQL in contenitore o portatile | schema, migrazioni, seed, backup cifrato | migrazioni su copia, test di integrità |
| Applicazione Windows | Rust, .NET | `.exe`, installer MSI/Inno | test, firma, scansione |
| Applicazione Android e APK | JDK, Android SDK e Gradle, Kotlin, Flutter o Rust con `mobile-ffi` | APK e AAB firmati | build, lint, emulatore |
| ChromeOS | web app installabile (PWA), app Android, Linux (Crostini) | PWA, APK, pacchetto `.deb` | Lighthouse PWA, test su emulatore |
| Script e automazioni | Python, PowerShell, Rust | script con ambiente fissato | test |
| 3D e CAD | Blender, FreeCAD, AutoCAD, ArchiCAD via `app-bridge` | file di scena e disegni | operazioni del catalogo chiuso |
Elementi trasversali che rendono l'app adatta a ogni contesto: gestione delle firme con chiavi nel vault (mai nella cartella del progetto), controllo delle dipendenze e della licenza prima dell'installazione, controllo versione Git per progetto con commit automatici dell'agente, anteprima integrata, terminale interno con registro, esecuzione dei test e correzione guidata dall'agente, esportazione e backup cifrato del progetto, modello offline e modello remoto selezionabili per progetto, plug-in e server MCP con permessi dichiarati. Il profilo vive in `solar-templates`, che dipende solo dal dominio.

## 7. Decisioni di Nunzio (2026-12-28)
- Guscio grafico con **Slint**.
- **Un solo installer e un solo punto d'ingresso** per chat volante e Solar; la chat volante Python resta un processo figlio gestito finché non sarà portata in Rust.
- Ordine delle fasi scelto dall'architetto: vedi `docs/it/solar/06-test-e-fasi.md`.

## 8. Documenti di dettaglio
1. [Moduli, confini e contratti](../solar/01-moduli-e-contratti.md)
2. [API locale e MCP](../solar/02-api-e-mcp.md)
3. [Sicurezza, sandbox e consensi](../solar/03-sicurezza-e-sandbox.md)
4. [Esecuzione, agenti e background](../solar/04-esecuzione-agenti-background.md)
5. [Fabbrica di progetti](../solar/05-fabbrica-progetti.md)
6. [Test locali, fasi e accettazione](../solar/06-test-e-fasi.md)
