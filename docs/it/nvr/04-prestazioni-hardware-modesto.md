# NVR Argo 04: prestazioni su hardware modesto

Obiettivo: 8 telecamere 1080p con registrazione continua e riconoscimento oggetti su un mini PC economico (4 core, 8 GB di RAM, nessuna GPU dedicata), e fino a 32 telecamere con una GPU. I numeri sotto sono **obiettivi di progetto da verificare con benchmark**, non misure già ottenute: la fase 1 li trasforma in prove ripetibili (`bench-core`).

## 1. Principi
1. **Non decodificare ciò che non serve**: la registrazione copia i pacchetti senza ricodificare (già così); l'analisi usa il sotto-flusso a bassa risoluzione.
2. **Fare lavoro costoso solo quando serve**: cancello di movimento prima del rilevatore; rilevatore prima di volti o targhe.
3. **Cadenza adattiva**: fotogrammi analizzati al secondo variabili da 1 a 10, in base ad attività, tracce aperte e carico.
4. **Zero copie**: i fotogrammi si prestano tra stadi, non si copiano; buffer riusati da un pool.
5. **Degradare prima l'IA, mai la registrazione**: sotto pressione si riduce la cadenza, poi si passa al provider più leggero, poi si ferma l'IA; la registrazione ha priorità massima.
6. **Una sola decodifica per flusso**, condivisa tra analisi e diretta quando possibile.

## 2. Pipeline di analisi
| Stadio | Costo tipico atteso | Tecnica |
|---|---|---|
| Decodifica sotto-flusso | basso | sotto-flusso 640×360 a 5 fotogrammi al secondo, decodifica hardware se disponibile |
| Cancello di movimento | molto basso | differenza su griglia ridotta con soglie adattive, regione di interesse, soppressione di luci e ombre |
| Rilevatore | medio-alto | modello leggero quantizzato a 8 bit, ingresso piccolo, una passata per più telecamere in batch |
| Tracker | trascurabile | associazione per sovrapposizione e movimento previsto |
| Volti e targhe | alto, raro | solo su ritagli di oggetti pertinenti e con opt-in |
| Embedding semantico | medio, raro | solo sul miglior fotogramma di ogni evento |

Se il cancello non vede movimento, il rilevatore non gira: in una scena quieta il costo dell'IA tende a zero. Un controllo a bassa frequenza (ogni pochi secondi) resta attivo per catturare oggetti fermi comparsi lentamente.

## 3. Budget di risorse (obiettivi)
| Risorsa | Obiettivo con 8 telecamere, solo CPU | Obiettivo con GPU |
|---|---|---|
| CPU in registrazione | sotto il 2% di un core per telecamera | invariato |
| CPU in analisi, scena quieta | sotto il 5% totale | sotto il 3% |
| Memoria | sotto 1,5 GB per l'intero NVR | sotto 3 GB più memoria del modello |
| Latenza evento | sotto 2 secondi dal primo fotogramma utile | sotto 1 secondo |
| Latenza diretta | sotto 1,5 s (LL-HLS), sotto 500 ms (WebRTC) | invariato |
| Scrittura disco | pari al bitrate del flusso principale, a blocchi sequenziali | invariato |
Il piano di capacità di `cam-hwscan` viene esteso con questi budget per calcolare quante telecamere possono avere IA, quante solo registrazione e quante diretta, e mostra la spiegazione all'utente.

## 4. Adattività
- **Controllo a ciclo chiuso**: un controllore osserva carico CPU/GPU, coda dei fotogrammi e latenza e regola cadenza, risoluzione dell'analisi e provider. Con isteresi, per non oscillare.
- **Priorità**: registrazione e riproduzione > allarmi a regole > rilevamento > ricerca semantica > manutenzione (riduzione di qualità, compattazione).
- **Manutenzione fuori orario**: ricodifica a bassa priorità e compattazione solo in fasce a carico basso e con disco non sotto pressione.
- **Disco**: scrittura sequenziale, segmenti da 60 secondi (configurabile 10-600), cancellazione per segmento intero, quota per telecamera, avviso a disco quasi pieno prima dello sfratto, volume separato per metadati veloci.
- **Rete**: diretta con più qualità (sotto-flusso per la griglia, flusso principale solo a schermo intero), limite di banda per spettatore.

## 5. Accelerazione e offload
- Decodifica: hardware dove il piano lo permette (GPU integrate e discrete), ripiego software automatico.
- Inferenza: provider in ordine (sezione 4 di `01`), ognuno misurato all'avvio con un breve test di velocità, non dichiarato.
- **Offload sul mesh**: il PC di Nunzio (RTX 4060 Ti, 48 GB, i9-11900F) può servire da nodo di inferenza per i dispositivi deboli. Arrivano solo fotogrammi di analisi già mascherati, su mTLS; se il nodo non risponde entro la soglia, si passa alla CPU locale senza perdere registrazione né eventi. Il nodo remoto non vede l'archivio.

## 6. Qualità del rilevamento
- Soglie per classe e per telecamera, con taratura guidata: l'utente segna falsi positivi e mancati dall'elenco eventi e il sistema propone soglie e maschere (nessun addestramento in cloud).
- Conferma a più fotogrammi per ridurre i falsi positivi, con tempi diversi per persone (rapido) e animali o veicoli.
- Valutazione su un set privato etichettato dall'utente: precisione e richiamo mostrati per telecamera nel pannello salute.
- Notte e infrarossi: modalità dedicata con soglie e cancello diversi; avviso se la telecamera cambia modalità e peggiora la qualità.

## 7. Prove di carico (vedi fase 1 e 7)
- Banco con `cam-sim` che simula fino a 64 flussi con scene sintetiche e glitch di rete.
- Prove di immersione di 72 ore con riavvii casuali di telecamere e riempimento del disco.
- Metriche pubblicate nel pannello salute: fotogrammi persi, latenza di ogni stadio, uso memoria, coda, provider attivo.
