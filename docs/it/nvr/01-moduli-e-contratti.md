# NVR Argo 01: moduli e contratti

Principi: Clean Architecture (dominio puro in Rust senza I/O, adattatori ai bordi), un crate per responsabilità, file sotto 500 righe, nessun commento nel codice, nessun testo visibile fuori dai cataloghi i18n. I crate esistenti non cambiano contratto: si estendono con campi opzionali e moduli nuovi.

## 1. Vista d'insieme
```
telecamera ──RTSP──► nvr-ingest ──► flusso principale ──► cam-record ──► vault-media (NVM2)
                         │
                         └──► sotto-flusso ──► nvr-gate ──► nvr-infer ──► nvr-track ──► nvr-event
                                                                                            │
        nvr-ring (pre-registrazione cifrata) ◄──────────────────────────────────────────────┤
        nvr-clip (montaggio clip, miglior fotogramma) ◄─────────────────────────────────────┤
        nvr-store (journal cifrato + indici) ◄──────────────────────────────────────────────┤
        nvr-search (testo + semantica)                                                       ├──► nvr-notify (MQTT, push, webhook)
        nvr-live (WebRTC / LL-HLS)                                                           └──► cam-rules (regole di scena)
        nvr-health · nvr-export · nvr-offload
```
Ogni freccia è un contratto tipizzato. Il dominio non conosce FFmpeg, ONNX o il disco.

## 2. Moduli
| Crate (nuovo salvo dove indicato) | Responsabilità unica | Riusa |
|---|---|---|
| `nvr-ingest` | supervisione dei flussi: doppio flusso per telecamera, riconnessione con backoff, rilevamento di flussi congelati, scelta decodifica hardware o software | `cam-net`, `cam-profiles`, `cam-hwscan` |
| `cam-record` (esistente) | scrittura segmenti senza ricodifica, maschere, riavvio | `vault-media` |
| `nvr-gate` | cancello di movimento sul sotto-flusso: differenza adattiva, soppressione di luci, ombre e pioggia, regione di interesse | `cam-zone`, `vision-core::cadence` |
| `nvr-infer` | trait `Detector` con catena di provider; pre/post-elaborazione, soglie per classe, batch tra telecamere | registro modelli |
| `nvr-models` | registro dei modelli con scheda (licenza, fonte, hash, dataset, classi, quantizzazione), verifica firma, rifiuto senza scheda | `seal-core` |
| `nvr-track` | tracker multi-oggetto (associazione per sovrapposizione e movimento previsto, ricomparsa dopo occlusione), permanenza in zona, attraversamento linee | `cam-zone`, `presence-core` |
| `nvr-event` | ciclo di vita dell'evento: nuovo, aggiornato, concluso; fusione di eventi vicini; punteggio e miglior fotogramma | `cam-event` |
| `nvr-ring` | buffer ad anello cifrato dei segmenti brevi per la pre-registrazione, in RAM con rotazione su disco veloce | `vault-media` |
| `nvr-clip` | montaggio delle clip evento (pre + evento + post) con tagli su fotogrammi chiave, senza ricodifica | `nvr-core::catalog` |
| `nvr-store` | archivio append-only cifrato di eventi, tracce e miniature, con catena di hash e compattazione | `nvr-core::index` (indice cieco) |
| `nvr-search` | ricerca per testo, per tempo e per similarità semantica su vettori cifrati | `core_brain::embedder`, `nvr-core::index` |
| `nvr-retention` (estende `nvr-core::retention`) | regole per etichetta, livello freddo, riduzione di qualità dei segmenti vecchi, quote per telecamera | `nvr-core` |
| `nvr-live` | diretta a bassa latenza (WebRTC e LL-HLS), audio bidirezionale, limiti di spettatori e banda | `cam-proto` |
| `nvr-notify` | uscita MQTT con scoperta automatica, push, webhook firmati, limitazione e raggruppamento | `bus-core` |
| `nvr-health` | salute dei flussi, disco (SMART), orologio, latenza, qualità immagine, diagnosi | `telemetry-core`, `cam-hwscan` |
| `nvr-export` | pacchetto prova: clip, metadati, catena di hash, firma Ed25519, filigrana, registro di custodia | `seal-core`, `peer-ledger` |
| `nvr-offload` | delega sicura dell'inferenza a un nodo con GPU del mesh, con ripiego locale | `peer-net`, `node-core` |
| `nvr-api` | confine REST/JSON-RPC/MCP, validazione, ruoli, limiti | `mcp-core`, `authz-core` |

Le funzioni facoltative e sensibili (volti, targhe, riconoscimento voce) vivono dietro un flag e usano `face-core`, `cam-detect` e `ear-core`: restano spente di default.

## 3. Contratti principali (descritti, nessun codice)
- **Frame di analisi**: identificativo telecamera, istante monotono e di parete, dimensioni, formato, buffer prestato (mai copiato), scala della maschera.
- **Rilevamento**: classe, punteggio, riquadro normalizzato 0-1000, modello e versione.
- **Traccia**: identificativo stabile, classe dominante, storico dei riquadri, zone attraversate, tempo di permanenza, punteggio massimo.
- **Evento**: identificativo, telecamera, intervallo, stato, etichette, zone, miglior fotogramma, riferimenti ai segmenti, punteggio, origine (interna, MQTT, ONVIF), regola che l'ha generato.
- **Segmento** (esistente): identificativo, telecamera, inizio, durata, byte, livello, audio, video.
- **Piano di conservazione** (esistente, esteso): promozioni, scadenze, sfratti, byte tenuti; nuovi campi per riduzione di qualità e livello freddo.
- **Scheda modello**: nome, versione, licenza, fonte, hash, dataset, classi, ingresso, quantizzazione, provider ammessi.
Tutti i formati portano `v` di versione, usano `deny_unknown_fields` e hanno casi d'oro in `nvr/fixtures/`.

## 4. Catena di provider dell'inferenza (ADR-0003)
Ordine configurabile, prima il disponibile e più veloce:
1. nodo remoto con GPU del mesh (`nvr-offload`), solo se autenticato e attivo;
2. acceleratore locale (GPU discreta o integrata, NPU);
3. CPU con modello quantizzato a 8 bit;
4. nessuna IA: solo movimento, registrazione e allarmi a regole.
Ogni provider dichiara latenza misurata, memoria e classi supportate. Il passaggio da uno all'altro è automatico e registrato nel registro di audit, mai silenzioso. Il runtime è isolato in un processo con sandbox (nessuna rete, sola lettura del modello, memoria limitata); i pesi vengono letti solo dopo la verifica della scheda.

## 5. Ciclo di vita dell'evento
1. Il cancello rileva movimento nella regione di interesse e sveglia l'analisi della telecamera.
2. Il rilevatore gira sul sotto-flusso con cadenza adattiva; il tracker assegna identità.
3. Alla prima conferma (soglia per classe e numero minimo di fotogrammi) nasce un evento *nuovo*; `nvr-ring` fissa il pre-roll.
4. Finché l'oggetto è presente l'evento è *aggiornato* a intervalli: zone, permanenza, miglior fotogramma.
5. Dopo un tempo di assenza configurabile l'evento è *concluso*; `nvr-clip` produce la clip e `nvr-retention` promuove i segmenti al livello evento.
6. `nvr-store` scrive il record cifrato, `nvr-notify` pubblica, `cam-rules` valuta le azioni.
Il dominio è una macchina a stati pura, testabile con tempo simulato.

## 6. Archiviazione
- **Video**: segmenti NVM2 (esistenti). Aggiunta di un livello *freddo* su volume separato e di un job di riduzione di qualità per i segmenti vecchi (ricodifica a basso bitrate in processo con priorità bassa e solo fuori orario).
- **Metadati**: journal append-only a segmenti, ogni record cifrato con chiave derivata dal giorno; catena di hash per rilevare manomissioni; compattazione periodica; indici ricostruibili dal journal. Scelta di partenza: nessun database esterno, coerente con `Catalog` e `BlindIndex` già presenti.
- **Miniature e miglior fotogramma**: cifrati come blob NVB1 (formato esistente).
- **Vettori semantici**: cifrati, caricati in memoria solo dopo sblocco della chiave di sessione.

## 7. Interfaccia (responsive e i18n)
Estensione di `client_web/src/subapps/videosorveglianza`: una cartella per funzione, con vista, logica, stili, tipi e lingue insieme.
- `eventi/`: elenco e timeline con filtri per etichetta, zona, telecamera; miniature cifrate decifrate nel browser solo su sessione sbloccata.
- `diretta/`: griglia adattiva da 1 a 16 riquadri, qualità automatica in base a banda e dispositivo, comandi PTZ e audio.
- `ricerca/`: barra unica in linguaggio naturale con suggerimenti, risultati con salto al punto del video.
- `salute/`: stato flussi, disco, carico IA, avvisi.
- `esportazione/`: procedura guidata con anteprima e verifica del pacchetto.
Ogni stringa è una chiave nei cataloghi `it`, `en`, `fr`, `es`; layout verificato a 360, 768, 1280 e 1920 px, tastiera e lettori di schermo supportati, scala del carattere fino al 200%.
