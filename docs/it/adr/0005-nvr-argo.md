**[🇮🇹 Italiano]**

# ADR-0005: NVR Argo, videosorveglianza con autocalibrazione

- **Stato**: Accettato, fase 0 avviata · **Data**: 2026-12-28

## 1. In parole semplici
L'NVR di Nuxiva registra già i video cifrati. Argo aggiunge il riconoscimento di persone, veicoli e animali, la ricerca, la diretta e le notifiche, adattandosi da solo all'hardware dell'utente e con impostazioni totalmente separate dal resto di Nuxiva. Il piano completo è in `docs/it/nvr/`.

## 2. Decisioni
1. **Design originale**: Viseron (MIT) è stato studiato solo per le capacità; nessun codice o testo riusato.
2. **Inferenza**: ONNX Runtime in un processo isolato, con catena di provider (nodo remoto, acceleratore, CPU quantizzata, nessuna IA). Da implementare in fase 3.
3. **Modelli**: solo licenze permissive verificate o modelli propri, con scheda obbligatoria.
4. **Metadati**: journal append-only cifrato con catena di hash, coerente con `nvr-core`.
5. **Diretta**: prima LL-HLS, poi WebRTC dietro flag.
6. **Biometria**: volti, voci e targhe spenti di default, attivazione per persona.
7. **Autocalibrazione**: scheda hardware misurata e profilo calcolato da una funzione pura (`nvr-calibrate`); la registrazione ha sempre priorità sull'IA.
8. **Indipendenza**: l'NVR ha impostazioni, chiavi, ruoli e percorsi propri; l'integrazione con Nuxiva è opzionale.
9. **Offload**: nodo con GPU del mesh opzionale, con ripiego locale.

## 3. Conseguenze
Nuovi crate `nvr-*` nel workspace nativo, una fase alla volta, ciascuna chiusa da un commit su `beta`. Cambiare una di queste scelte richiede un ADR nuovo con migrazione.
