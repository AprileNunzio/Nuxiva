# NVR Argo 00: panoramica, studio di Viseron e confronto

Questo documento apre il piano per potenziare il sistema NVR di Nuxiva (nome in codice **Argo**). Il piano è un design originale: Viseron è stato studiato solo per capire quali capacità servono a un NVR moderno, non per copiarne codice, testi o struttura interna.

## 1. Indice del piano
| File | Contenuto |
|---|---|
| `00-panoramica-e-confronto.md` | obiettivi, licenze, confronto con Viseron, lacune |
| `01-moduli-e-contratti.md` | moduli, crate, flussi dati, formati |
| `02-api-e-mcp.md` | API locale, REST, MCP, eventi |
| `03-sicurezza-e-privacy.md` | zero-trust, cifratura, privacy, conformità |
| `04-prestazioni-hardware-modesto.md` | budget di risorse, adattività, offload |
| `05-test-e-fasi.md` | piramide dei test, fasi e criteri di accettazione, scelte |
| `06-autocalibrazione-e-impostazioni.md` | autocalibrazione dell'hardware e impostazioni NVR indipendenti (hanno precedenza) |
| `07-stato-implementazione.md` | cosa è fatto e cosa resta, fase per fase |

## 2. Obiettivi di Argo
1. Riconoscere persone, veicoli, animali e pacchi in modo affidabile, con ricerca in linguaggio naturale, anche su hardware modesto.
2. Registrare sempre cifrato, con conservazione a livelli, e consegnare prove esportabili e verificabili.
3. Restare locale per impostazione predefinita: nessun dato lascia la casa senza consenso esplicito.
4. Essere pilotabile da API e MCP con la stessa matrice di rischi del resto di Nuxiva.
5. Degradare con grazia: se manca la GPU, il disco è lento o una telecamera cade, il sistema continua a registrare.

Non obiettivi: cloud obbligatorio, riconoscimento biometrico attivo di default, sostituire il sistema di allarme certificato.

## 3. Licenze e condotta
- **Viseron**: la licenza pubblicata nel repository è MIT (copyright dell'autore originale). La MIT consente il riuso con avviso di copyright, ma Nuxiva è proprietario e questo piano non prevede alcun riuso di codice. Se in futuro si volesse includere anche una sola riga, serve l'avviso in `THIRD_PARTY_NOTICES.md` e una revisione dedicata.
- **Modelli di rilevamento**: la licenza del modello conta quanto quella del codice. Alcune famiglie molto diffuse sono distribuite con licenze copyleft forti (AGPL o GPL) incompatibili con un prodotto proprietario. Regola di Argo: ammessi solo modelli con licenza permissiva verificata (Apache-2.0, MIT, BSD) o addestrati da Nuxiva; ogni modello ha una scheda con licenza, fonte, hash e dataset dichiarato, e il registro rifiuta modelli senza scheda. Da riverificare modello per modello al momento dell'adozione.
- **FFmpeg**: resta un processo esterno con build LGPL, mai collegato come libreria (come già oggi in `cam-record`).
- **Dipendenze Rust**: `cargo deny` blocca licenze copyleft e crate non mantenuti.

## 4. Cosa offre Viseron (da documentazione pubblica)
Capacità, descritte in generale e verificate sulle pagine pubbliche del progetto:
- NVR locale in container, con interfaccia web reattiva, editor di configurazione e visualizzatore dei log.
- Rilevamento oggetti con più motori (reti in stile YOLO via OpenCV, TensorFlow su acceleratore Coral, servizi esterni come CodeProject.AI) e rilevamento del movimento.
- Riconoscimento volti e targhe tramite servizi o librerie collegabili.
- Accelerazione hardware per decodifica e inferenza su più piattaforme (CUDA, OpenCL, VA-API/QuickSync, schede ARM).
- Registrazione continua e a eventi con più livelli di conservazione, e registrazione di «lookback» prima dell'evento.
- Zone e maschere per limitare dove si rileva.
- Timeline ed elenco eventi, MQTT con scoperta automatica per Home Assistant, notifiche Telegram, compatibilità ONVIF Profile S, autenticazione integrata.
- Architettura a componenti attivabili singolarmente.

## 5. Stato attuale di Nuxiva (verificato nel repository, branch beta)
| Area | Cosa esiste | Dove |
|---|---|---|
| Registrazione | demone `nuxiva-nvrd`: segmenti RTSP/RTSPS con `ffmpeg`, copia senza ricodifica, maschere di privacy impresse prima del disco, audio opzionale, riavvio con backoff | `native/crates/cam-record` |
| Catalogo e conservazione | catalogo segmenti, livelli continuo / evento / fissato, promozione dei segmenti vicini a un evento, quota disco, sostituzioni per telecamera | `native/crates/nvr-core` |
| Cifratura | formato NVM2 a blocchi con XChaCha20-Poly1305, chiavi derivate per giorno/telecamera/segmento (HKDF) | `native/crates/vault-media` |
| Ricerca | indice cieco (blind index) sulle trascrizioni, fusione trascrizione-parlanti, cluster delle voci | `nvr-core` |
| Privacy | stanze private, consenso e avviso per l'audio, esportazione e cancellazione per persona | `nvr-core/policy`, `agenti/domotica/nvr/privacy*` |
| Rete e protocolli | RTSP/RTSPS/ONVIF/Hikvision, scoperta, profili, PTZ nativo, guardia di rete | `cam-net`, `cam-onvif`, `cam-discover`, `cam-profiles`, `cam-ptz` |
| Analisi | zone, linee, manomissione, caduta, avvicinamento, sosta, copertura, targhe, colori, regole di scena | `cam-zone`, `cam-detect`, `cam-rules`, `cam-event` |
| Hardware | inventario GPU e dischi, piano di capacità (classe IA, flussi massimi, avvisi disco) | `cam-hwscan` |
| Eventi esterni | ingresso MQTT di motori NVR esterni, archivio eventi, ricerca testuale | `agenti/domotica/nvr` |
| Interfaccia | riproduzione con timeline, ricerca, trascrizione, procedura guidata telecamere, editor zone, pannello allarme | `client_web/src/subapps/videosorveglianza` |
| Strumenti agente | stato NVR, PTZ, registrazione, conservazione, «guarda ora» | `percezione/cameras/tools_nvr.py` |

## 6. Confronto e lacune
Legenda: ✔ presente e solido, ◐ parziale, ✖ assente. Le valutazioni di Nuxiva sono sul codice trovato; vanno riverificate a inizio fase 1.

| Capacità | Viseron | Nuxiva oggi | Obiettivo Argo |
|---|---|---|---|
| Registrazione senza ricodifica | ✔ | ✔ | mantenere |
| Cifratura a riposo dei video | ✖ nella documentazione pubblica | ✔ NVM2 | estendere a miniature, metadati, vettori |
| Maschere privacy impresse prima del disco | ✖ (maschere solo per il rilevamento) | ✔ | mantenere, aggiungere maschere dinamiche |
| Conservazione a livelli | ✔ | ✔ | aggiungere regole per etichetta, tier freddo, riduzione di qualità |
| Pre-registrazione (lookback) | ✔ | ◐ solo padding sui segmenti | buffer ad anello cifrato con clip esatte |
| Rilevamento oggetti in tempo reale | ✔ più motori | ✖ nessun motore di inferenza dedicato trovato; eventi da MQTT esterno o movimento a pixel | motore unico con catena di provider |
| Tracciamento oggetti (identità nel tempo) | ◐ | ◐ tracce semplici in Python | tracker dedicato in Rust |
| Filtro movimento per risparmiare CPU | ✔ | ◐ differenza di pixel a bassa risoluzione | stadio a cancello su sotto-flusso |
| Accelerazione hardware | ✔ ampia | ◐ inventario e piano, nessun uso nell'inferenza | decodifica e inferenza accelerate |
| Doppio flusso (analisi su sotto-flusso) | ✔ | ◐ | obbligatorio per telecamera |
| Zone, linee, maschere di rilevamento | ✔ zone e maschere | ✔ zone, linee, manomissione | mantenere |
| Volti | ✔ tramite servizi | ✔ `face-core` con liveness | solo opt-in, locale, cifrato |
| Targhe | ✔ tramite servizio | ◐ validazione e colori, OCR non incluso | OCR locale opt-in |
| Ricerca in linguaggio naturale | ✖ | ◐ testuale su descrizioni e trascrizioni | ricerca semantica su embedding cifrati |
| Audio con trascrizione e parlanti | ✖ | ✔ | mantenere |
| PTZ | ◐ | ✔ ONVIF nativo | auto-inseguimento e giri |
| ONVIF scoperta e profili | ✔ Profile S | ✔ | eventi ONVIF in ingresso |
| Visione in diretta | ✔ | ◐ istantanee e riproduzione segmenti | WebRTC e LL-HLS a bassa latenza, audio bidirezionale |
| MQTT / Home Assistant | ✔ | ◐ solo ingresso MQTT | uscita con scoperta automatica |
| Notifiche | ✔ Telegram | ◐ bus interno | notifiche con miniatura cifrata, webhook firmati |
| Esportazione prove | ◐ | ✖ | pacchetto firmato con catena di custodia |
| Autenticazione e ruoli | ✔ integrata | ✔ admin e CSRF | ruoli per telecamera, token a scope |
| Salute e diagnostica | ◐ log | ◐ stato demone | salute per flusso, disco, orologio, qualità |
| Distribuzione del carico | ✖ | ◐ mesh Nuxiva | offload sicuro dell'inferenza su un nodo con GPU |
| API/MCP per agenti | ✖ | ◐ strumenti agente | MCP completo con consensi |

### Dove Nuxiva è già meglio
Cifratura per segmento con chiavi derivate, maschere impresse prima del disco, audio con consenso e stanze private, ricerca cieca su testo cifrato, zero-trust sul mesh, verifica a catena dei registri.

### Cosa manca davvero (priorità)
1. Un motore di inferenza locale con provider intercambiabili e accelerazione.
2. Il cancello di movimento e il doppio flusso, per far girare l'IA solo quando serve.
3. Il buffer di pre-registrazione e il montaggio delle clip evento.
4. Il tracker e il ciclo di vita dell'evento (nuovo, aggiornato, concluso) con scelta del miglior fotogramma.
5. La diretta a bassa latenza e l'uscita MQTT/Home Assistant.
6. La ricerca semantica e l'esportazione di prove firmate.
7. La salute del sistema e le prove di carico.
