# NVR Argo 07: stato di implementazione

Aggiornato il 2026-12-28. Tutti i crate sono nel workspace nativo, compilano con `clippy -D warnings` e hanno test (99 test Rust verdi, test Python e client web verdi). Sono il **dominio puro** di ogni fase: logica, contratti e validazioni. Il crate `nvr-argo` collega il dominio al mondo reale: sonda hardware (CPU, disco, memoria, batteria), impostazioni e chiavi su disco cifrate, demone `nuxiva-argo` che decodifica un sotto-flusso con FFmpeg, applica cancello di movimento, tracker ed eventi, scrive il journal cifrato e alimenta il file eventi che `nuxiva-nvrd` usa per promuovere i segmenti. È provato end to end con un FFmpeg finto. Il supervisore Python lo avvia, e le rotte `GET /api/nvr/v2/status` e `GET/PUT /api/nvr/v2/settings` lo espongono. Il crate `nvr-onnx` esegue in Rust puro (tract) il modello YOLOX-nano (Apache-2.0, hash verificato) e riconosce persone, veicoli, animali e pacchi; senza modello il demone ripiega sul movimento. Eventi, ricerca testuale in italiano, pubblicazione MQTT con scoperta Home Assistant, strumento MCP `nvr_cerca_eventi` e pannello web NVR Argo sono collegati. La diretta è un flusso HLS (sottocomando `nuxiva-argo live`) avviato su richiesta, protetto dall'autenticazione admin, con limite di 4 telecamere e chiusura dopo 30 s di inattività; il flusso è una copia del video, quindi i browser lo riproducono solo se codificato H.264. Le notifiche Telegram usano un token cifrato nelle impostazioni dell'NVR (mai restituito dalle API) e il sottocomando `telegram-plan`. Restano da scrivere WebRTC, l'inferenza su GPU, gli embedding semantici e altri canali di notifica.

| Fase | Crate | Fatto | Da fare |
|---|---|---|---|
| 0 | `nvr-calibrate` | scheda hardware, profilo per telecamera, controllore adattivo | sonda che misura davvero CPU, GPU, disco |
| 1 | `nvr-settings` | impostazioni cifrate, versionate, validate, indipendenti | archivio su disco, migrazione dalle opzioni attuali, ruoli NVR |
| 2 | `nvr-gate`, `nvr-ring`, `nvr-clip` | cancello di movimento con ROI e soppressione luci, anello di pre-registrazione, piano clip | decodifica del sotto-flusso, montaggio file |
| 3 | `nvr-models`, `nvr-infer` | schede modello con licenze permissive e hash, catena di provider con ripiego, soglie, NMS | runtime ONNX isolato in processo, modelli reali |
| 4 | `nvr-track`, `nvr-event`, `nvr-store` | tracker, ciclo di vita evento, journal cifrato con catena di hash e crypto-erasure | persistenza su disco, miniature cifrate |
| 5 | `nvr-retention`, `nvr-search` | regole per etichetta, livelli, ricerca testuale e semantica | integrazione con il demone, modello di embedding |
| 6 | `nvr-notify`, `nvr-live` | argomenti MQTT e scoperta Home Assistant, firma webhook anti-replay, destinazioni consentite, limiti spettatori, playlist LL-HLS | client MQTT, server HLS/WebRTC |
| 7 | `nvr-api` | matrice ruoli, catalogo strumenti MCP con consensi, validazione richieste | rotte REST v2, server MCP, interfaccia web |
| 8 | `nvr-offload` | scelta nodo remoto con interruttore automatico, solo fotogrammi mascherati | trasporto mTLS sul mesh |
| 9 | `nvr-export` | pacchetto prova firmato Ed25519 con verifica offline | strumento `verify` da riga di comando, filigrana |

Prossimi passi: WebRTC, inferenza su GPU, embedding semantici, trasporto mTLS per l'offload, strumento `verify` per i pacchetti prova.
