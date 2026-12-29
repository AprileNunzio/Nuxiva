**[🇮🇹 Italiano]**

# ADR-0006: Nodi e dispositivi di Nuxiva, nucleo congelato

- **Stato**: Accettato, fasi N1-N5, N8-N10 e sicurezza fisica implementate come logica verificabile · **Data**: 2026-12-29

## 1. In parole semplici
Ogni dispositivo di casa (scheda a microcontrollore, mini PC, TV, tablet, telefono, PC, server) è un nodo di una rete personale. Il nucleo non conosce dispositivi: conosce capacità dichiarate, verificate con misure firmate e usate da un router che spiega ogni scelta. Aggiungere un dispositivo o un sensore nuovo significa aggiungere dati (manifest, profilo, voce di catalogo) e, se serve, un plugin firmato. Il piano completo è in `architettura-nodi/` (file 00-09) nei file di progetto.

## 2. Decisioni
1. **Capacità, non tipi**: `device_class` è un'etichetta informativa; il router ragiona solo su capacità approvate e misure.
2. **Nucleo congelato**: un test di cancello (`solar-gate`) fallisce se il codice dei crate dei nodi nomina un dispositivo, se un file supera 500 righe o contiene commenti, se una chiave di messaggio non è tradotta in it, en, fr, es. Un nodo con capacità inventata attraversa scoperta, approvazione, scansione e routing senza modifiche al nucleo.
3. **Contratti versionati**: `manifest/1`, `capability-catalog/1`, `task/1`, `probe/1`, `routing-policy/1`, `profile/1`, protocollo `nuxiva-node/1` con due codifiche (JSON e CBOR) provate equivalenti. Campi sconosciuti conservati e ignorati; campi obbligatori mancanti rifiutano.
4. **Zero-trust**: identità del nodo uguale all'hash della chiave pubblica; tutto firmato con separazione di dominio (Ed25519); scoperta che non concede nulla (nodo `pending`); associazione con SPAKE2 sul codice a 8 cifre, finestra di 2 minuti con presenza fisica e 5 tentativi; certificati brevi (massimo 7 giorni) con rinnovo a prova di possesso; revoca firmata monotona che non può restringersi; canale con MAC per direzione, scadenza e finestra anti-replay; aggiornamenti firmati con anti-rollback e controllo dell'hash; quarantena automatica su inondazione, firme errate ripetute, capacità non dichiarate e orologio incoerente.
5. **Router**: filtri duri (stato, capacità approvate, memoria, latenza, privacy, batteria), punteggio con pesi da politica dati, scelta con riserva, ripiego silenzioso, spiegazione tradotta, simulatore che riproduce le decisioni su log. I dati dei minori e riservati non lasciano mai la rete locale.
6. **Persone**: ruoli con default negato; la voce identifica ma non basta per le azioni sensibili (sblocco, acquisti, cancellazioni, invii esterni, permessi, sicurezza, dati dei minori), che richiedono almeno dispositivo fidato; modalità bambini con strumenti in lista consentita, limiti, conservazione solo al ribasso e promozione solo da un tutore.
7. **Audio**: arbitro del nodo più vicino con isteresi, nessun flusso prima della parola di attivazione, silenziamento, handoff continuo, uscita privata per contenuti personali.
8. **Profili comunitari**: segnalazioni opt-in, anonime, firmate, ripulite da dati personali; maturità da conferme indipendenti con soglie dati; profili firmati, solo dati con tarature entro intervalli, anti-rollback e revoca.
9. **Sicurezza fisica**: watchdog con ripristino solo da pulsante fisico, controllore indipendente con inviluppo di velocità, forza e zone, abilità nuove solo dopo simulazione e approvazione umana.
10. **Coordinatore di riserva**: istantanee firmate con epoca, passaggio solo con silenzio del principale e approvazione di una persona, il vecchio principale viene escluso dall'epoca.
11. **Driver e runtime**: sempre proposta con fonte consentita, firma, hash, punto di ripristino e approvazione; mai automatici.

## 3. Crate
| Crate | Responsabilità |
|---|---|
| `solar-node` | Contratti, catalogo capacità, firme, protocollo, nodo simulato, traduzioni |
| `solar-registry` | Stati dei nodi, approvazioni, scoperta filtrata, quarantena, audit |
| `solar-pairing` | PAKE, certificati, revoca, canale autenticato, aggiornamenti firmati |
| `solar-router` | Misure firmate, livelli, router di compiti e modelli, simulatore, driver |
| `solar-people` | Ruoli, conferme, identificazione vocale, modalità bambini |
| `solar-audio` | Arbitro, porta di cattura, handoff, uscite |
| `solar-profiles` | Profili, segnalazioni, maturità, piano firmware |
| `solar-safety` | Watchdog, inviluppo di sicurezza, abilità |
| `solar-standby` | Coordinatore di riserva |
| `solar-wire` | Trasporto leggero: pacchetti con controllo, code a priorità, consegna con conferma e ripetizioni, battito adattivo, limite di banda |
| `solar-integrations` | Conversazione vocale a turni con interruzione, mappa domotica e guardia degli attuatori, flussi RTSP e ascolto delle telecamere con regole di privacy, piano di autoscoperta |
| `solar-syncnet` | Sincronizzazione tra PC su rete: scambio di vettori di versione e operazioni in pacchetti, lavoro offline riallineato, dispositivi non fidati respinti |
| `solar-gate` | Cancello di architettura e test di integrazione |

## 4. Non realizzato qui
Socket QUIC e CoAP reali, adattatori e firmware per dispositivi specifici, app Android e TV, modelli vocali e di impronta, controller Matter, decodifica video. La logica che li governa (pacchetti, consegna, turni, guardie, privacy, piani) è nei crate sopra e questi componenti la useranno senza modificarla. La console 8080 espone l'elenco dei nodi solo dopo l'accesso con passkey.
