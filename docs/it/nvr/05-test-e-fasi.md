# NVR Argo 05: test, fasi e criteri di accettazione

## 1. Piramide dei test
| Livello | Strumento | Cosa verifica | Dove gira |
|---|---|---|---|
| Unità | `cargo test` | macchina a stati degli eventi, tracker, retention, cifratura, validazione | locale e CI Linux e Windows |
| Proprietà | `proptest` | percorsi mai fuori dalla radice, round-trip NVM2 e journal, il piano di conservazione non supera mai la quota né tocca i fissati, mai panico su input arbitrario | locale e CI |
| Fuzzing | `cargo fuzz` | parser di intestazioni, JSON delle API, URI, MQTT, ONVIF, argomenti dei processi figlio | notturno |
| Contratto | casi d'oro in `nvr/fixtures/` | formati su disco, API v2, strumenti MCP, migrazioni | locale e CI |
| Integrazione | `cam-sim` e finti (`FakeDetector`, `FakeClock`, `FakeCamera`) | ciclo completo flusso → evento → clip → notifica, riavvii, ripresa | locale e CI |
| Sandbox | processi sonda | l'analisi non apre socket, FFmpeg non legge il vault, limiti di memoria applicati | CI Linux, `windows-latest` |
| Accuratezza | set etichettato privato e set sintetico | precisione e richiamo per classe, falsi positivi per ora di quiete | locale, manuale prima del rilascio |
| Prestazioni | `bench-core` | budget di `04`, latenze di stadio, regressioni oltre il 10% bloccano la CI di fase | macchina di riferimento e PC di Nunzio |
| Immersione | 72 ore con `cam-sim` | perdite di memoria, descrittori, crescita del journal, recupero dopo guasti | notturno, a fine fase |
| Interfaccia | istantanee e test di accessibilità | layout a 360, 768, 1280, 1920 px, quattro lingue, testo lungo, scala 200%, tastiera | locale e CI |
| Sicurezza | revisione ASVS livello 2, `cargo audit`, `cargo deny` | vedi `03` | CI e fine fase |

Regole: ogni difetto trovato diventa prima un test che fallisce; nessun test viene saltato o messo in quarantena per tornare verde; dopo un errore si rilanciano solo i test falliti finché la correzione non regge, poi una volta la suite intera.

## 2. Prove manuali per Nunzio
Ogni fase termina con un elenco di passi da provare a mano, scritto nel changelog, e con una build beta installabile. Prove ricorrenti: aggiunta di una telecamera dalla procedura guidata, scena con persona e auto davanti alla telecamera, scollegamento della rete della telecamera, riempimento del disco, riavvio del PC durante la registrazione, ricerca «persona ieri sera in giardino», esportazione di una clip e sua verifica su un altro computer.

## 3. Regole contro i ripensamenti
1. Ogni fase chiude i propri contratti con casi d'oro prima che la successiva li usi.
2. Una fase non cambia contratti delle precedenti: li estende con campi opzionali.
3. Le scelte di piattaforma stanno in un ADR (`adr/0005-nvr-argo.md`, da scrivere in fase 0); cambiarle richiede un ADR nuovo con migrazione.
4. Funzioni sperimentali stanno dietro un flag e fuori dalla build di rilascio.
5. Nessun file supera 500 righe, nessun commento nel codice, nessun testo visibile fuori dai cataloghi i18n.
6. Lavoro solo su `beta`; il passaggio a `main` lo decide Nunzio.

## 4. Fasi e accettazione
| Fase | Contenuto | Accettazione |
|---|---|---|
| 0 Fondamenta | ADR 0005, riverifica dello stato di `nvr-*` e `cam-*`, benchmark di base con `cam-sim`, schede dei modelli candidati con verifica delle licenze, set di prova | misure di base pubblicate nel repository; ogni modello candidato ha licenza permissiva verificata o è scartato; `cargo deny` bloccante |
| 1 Ingresso e salute | `nvr-ingest` con doppio flusso, riconnessione, flussi congelati, `nvr-health` | 8 flussi simulati con perdite casuali recuperano da soli; stato per flusso corretto in API; nessun processo figlio senza sandbox |
| 2 Cancello e pre-roll | `nvr-gate`, `nvr-ring`, `nvr-clip` | clip evento con almeno 5 secondi prima e dopo, senza ricodifica; in scena quieta analisi sotto il budget; fuzz senza arresti |
| 3 Inferenza | `nvr-models`, `nvr-infer` con provider CPU quantizzato, processo isolato, `FakeDetector` | modello senza scheda rifiutato; sandbox verificato; latenza e memoria entro budget sulla macchina di riferimento |
| 4 Tracker ed eventi | `nvr-track`, `nvr-event`, `nvr-store` cifrato con catena di hash | ciclo nuovo → aggiornato → concluso su scene sintetiche; journal manomesso rilevato; crypto-erasure di un giorno provata |
| 5 Conservazione e ricerca | regole per etichetta, livello freddo, riduzione di qualità, `nvr-search` testuale e semantica | piano di conservazione mai oltre quota e mai sui fissati (proprietà); ricerca «persona ieri in giardino» corretta sul set di prova; indici ricostruibili dal journal |
| 6 Diretta e notifiche | `nvr-live` (prima LL-HLS, poi WebRTC), `nvr-notify` con MQTT e webhook firmati | latenza entro budget; scoperta automatica in Home Assistant; webhook ripetuto rifiutato; SSRF bloccato dai test |
| 7 API v2, MCP e interfaccia | `nvr-api`, strumenti MCP con consensi, nuove viste responsive e i18n a quattro lingue | tutti i metodi con casi d'oro; MCP esterno negato senza consenso; istantanee a quattro larghezze; accessibilità da tastiera |
| 8 Offload e GPU | `nvr-offload` sul mesh, provider GPU, controllore adattivo | nodo spento o lento: passaggio a CPU senza perdere eventi; nodo remoto non legge l'archivio; budget con GPU rispettati su PC di Nunzio |
| 9 Prove e rifinitura | esportazione firmata con `verify` offline, volti e targhe opt-in, immersione 72 ore, revisione di sicurezza finale | pacchetto verificato su macchina pulita; funzioni biometriche spente di default e cancellazione completa provata; nessun difetto aperto di gravità alta |

Ogni fase passa i controlli (formattazione, `clippy -D warnings`, test, audit) in CI su Linux e Windows. Per limitare l'attesa della CI, ogni fase si chiude con un solo commit su `beta`.

## 5. Rischi principali
| Rischio | Mitigazione |
|---|---|
| Licenza dei modelli incompatibile | scheda obbligatoria e verifica in fase 0; alternative permissive o modelli addestrati in casa |
| Troppi falsi positivi, utente disattiva tutto | conferma multi-fotogramma, taratura guidata, metriche per telecamera |
| Hardware troppo debole | piano di capacità onesto, degradazione automatica, offload |
| Complessità del WebRTC | partire da LL-HLS, WebRTC in seconda battuta dietro flag |
| Dati personali esposti da un agente | consensi, risposte senza immagini, limiti di volume, audit |
| Conformità legale | informativa generata, valori prudenti, revisione di un consulente prima del rilascio pubblico |

## 6. Scelte (Nunzio ha delegato: valgono le raccomandazioni)
| # | Scelta | Raccomandazione |
|---|---|---|
| 1 | Runtime di inferenza | ONNX Runtime isolato in un processo (più accelerazioni disponibili) rispetto a un motore tutto Rust (meno dipendenze ma meno modelli e meno velocità) |
| 2 | Politica sui modelli | solo licenze permissive verificate o modelli propri; niente modelli sotto licenza copyleft forte |
| 3 | Archivio dei metadati | journal cifrato proprio, coerente con l'esistente; alternativa SQLite cifrato se servono query complesse |
| 4 | Diretta | prima LL-HLS (più semplice e robusta), poi WebRTC per bassa latenza e audio bidirezionale |
| 5 | Biometria | volti, voci e targhe spenti di default, attivazione per singola persona |
| 6 | Offload sul PC con GPU | sì, opzionale, con ripiego locale |
| 7 | Nome e confine del progetto | «Argo» come nome in codice, crate `nvr-*` nel workspace nativo, documenti in `docs/it/nvr` |
