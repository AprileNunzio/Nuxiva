# NVR Argo 03: sicurezza zero-trust e privacy

Ipotesi di partenza: la rete locale può essere ostile, una telecamera può essere compromessa, un modello scaricato può essere manomesso, un client MCP può essere ingannato. Nessun componente si fida di un altro solo perché è «dentro».

## 1. Modello delle minacce
| Minaccia | Esempio | Contromisura principale |
|---|---|---|
| Telecamera ostile | flusso malformato che manda in crisi il decodificatore | FFmpeg in sandbox, limiti di memoria e tempo, flusso mai fidato, fuzzing |
| Furto del disco | rimozione dell'unità | tutto cifrato a riposo: video, miniature, metadati, vettori |
| Furto di credenziali | password RTSP nei log o nelle URL | credenziali solo nel vault, mai in URL registrate, redazione nei log |
| SSRF | URL di telecamera o webhook che punta a servizi interni | `netguard`, elenchi consentiti, nessun reindirizzamento seguito |
| Injection negli argomenti | URI che inizia con `-` o contiene spazi | validazione già presente in `cam-record`, estesa a ogni processo figlio, argv mai da shell |
| Modello manomesso | pesi sostituiti | scheda firmata, hash verificato, sola lettura, processo isolato |
| Agente ingannato | richiesta MCP che chiede di esportare tutto | consensi espliciti, scope ridotti, limiti di volume, audit |
| Manomissione dei registri | cancellazione di un evento scomodo | catena di hash e firma, verifica periodica, copia dell'ultimo hash su un nodo del mesh |
| Esfiltrazione dal mesh | nodo offload compromesso | mTLS, il nodo riceve solo fotogrammi di analisi ritagliati e mascherati, mai l'archivio |
| Abuso della privacy | uso del volto o della voce senza base | opt-in per persona, funzioni biometriche spente di default |

## 2. Cifratura
- **Gerarchia delle chiavi**: chiave principale nel vault del sistema (DPAPI/TPM su Windows, keystore del sistema altrove) → chiave per giorno e telecamera (HKDF, come oggi) → chiave per segmento. Si aggiungono chiavi separate per metadati, miniature e vettori, derivate con etichette di dominio distinte, così la compromissione di una classe non apre le altre.
- **Algoritmi**: XChaCha20-Poly1305 a blocchi con associazione di intestazione (AAD) già in uso; firme Ed25519; hash SHA-256; confronti a tempo costante; azzeramento della memoria delle chiavi (`zeroize`).
- **Rotazione**: chiave principale ruotabile senza ricodificare l'archivio (le chiavi di giorno vengono riavvolte); nuove chiavi per i segmenti dal momento della rotazione; procedura di recupero con frase di ripristino custodita dall'utente.
- **Cancellazione sicura**: cancellare la chiave di un giorno rende illeggibile quel giorno (crypto-erasure) anche se i blocchi restano sul disco; usata per «diritto all'oblio» e per le scadenze.
- **In transito**: TLS 1.3, certificati verificati, SRTP/DTLS per WebRTC, nessun protocollo in chiaro oltre al flusso RTSP della telecamera quando non supporta RTSPS (segnalato in salute come rischio e isolabile in una rete dedicata).
- **Indice cieco**: la ricerca testuale usa token resi opachi con chiave segreta (esistente); i vettori semantici stanno cifrati e vengono sbloccati solo a sessione attiva.

## 3. Isolamento dei processi
Un processo per responsabilità, ognuno con privilegi minimi:
| Processo | Rete | Disco | Note |
|---|---|---|---|
| `nvr-ingest` + FFmpeg | solo verso le telecamere dichiarate | scrive solo nella radice segmenti | sandbox, nessun accesso al vault |
| `nvr-infer` | nessuna | legge i modelli, nessuna scrittura | prestito di fotogrammi in memoria condivisa sola lettura |
| `nvr-store` | nessuna | scrive il journal | unico detentore delle chiavi di metadati |
| `nvr-live` | verso i client autenticati | legge segmenti | decifra su richiesta con chiave a vita breve |
| `nvr-notify` | solo destinazioni consentite | nessuna | non vede mai video, solo riferimenti |
| `nvr-api` | locale | nessuna | applica ruoli, limiti e consensi |
Su Windows: Job Object e token ristretto, come nel piano di Solar; su Linux: namespace, seccomp e cgroup. Il processo che decodifica non può leggere il vault.

## 4. Autenticazione e autorizzazione
- Sessioni con scadenza breve e rinnovo; token a scope per agenti e integrazioni; ruoli per telecamera (un ospite può vedere solo la telecamera del vialetto).
- Tentativi di accesso limitati con blocco progressivo; registrazione di ogni accesso a diretta, clip e esportazione.
- Nessuna password di telecamera predefinita accettata: la procedura guidata la fa cambiare o isola la telecamera.
- Ogni azione ad alto rischio richiede conferma recente dell'utente (riautenticazione) oltre al consenso MCP.

## 5. Integrità e prove
- Registro di audit a catena di hash firmata (stesso schema del resto di Nuxiva) per accessi, configurazioni, esportazioni, cambi di provider e cancellazioni.
- Pacchetto di esportazione: clip, metadati, hash di ogni segmento, firma Ed25519, istante e fuso, versione del software, registro di custodia, filigrana opzionale. Strumento `verify` offline che chiunque può eseguire.
- Orologio: confronto periodico con la fonte di tempo del sistema; deriva oltre la soglia genera un avviso e viene marcata sugli eventi.

## 6. Privacy per progetto
- **Locale per impostazione predefinita**: nessuna immagine esce dalla casa senza consenso per destinazione.
- **Minimizzazione**: si conservano i metadati necessari; le miniature hanno scadenza propria, più breve del video.
- **Stanze private** (esistente): bagno, camere e simili non registrano audio e, per scelta, nemmeno video; elenco estendibile dall'utente.
- **Maschere dinamiche**: zone che coprono vicini, strada pubblica o finestre, impresse prima della scrittura su disco, anche per la diretta e per i fotogrammi inviati ai nodi offload.
- **Biometria**: volti e voci sono dati di categoria particolare. Spenti di default; attivazione per singola persona con consenso registrato, cancellazione e portabilità integrali (già presenti per le voci), nessuna identificazione di sconosciuti.
- **Targhe**: opt-in, conservate con scadenza breve.
- **Avviso**: cartello e informativa generati dal sistema per le telecamere che inquadrano aree comuni; l'audio resta bloccato finché l'avviso non è attivo (già implementato).
- **Conservazione**: i valori predefiniti sono prudenti e configurabili. Per l'Italia il Garante per la protezione dei dati personali indica tempi brevi di conservazione per la videosorveglianza, salvo esigenze motivate; il piano propone un valore iniziale di 72 ore per il continuo e 30 giorni per gli eventi e lascia la verifica a un consulente legale prima del rilascio.
- **Registro dei trattamenti**: esportabile dall'interfaccia, utile per il titolare del trattamento.

## 7. Gestione degli errori e osservabilità
- Errori come tipi (`Result`), mai eccezioni silenziate; i `try`/`catch` stanno solo ai confini di I/O, rete e processi figlio, e ogni errore finisce nel gestore globale con codice stabile, contesto redatto e contatore.
- I log non contengono credenziali, URL con segreti, né contenuti di trascrizioni; i livelli sono configurabili e rotati.
- Ogni limite superato (memoria, tempo, dimensione) produce un evento di salute, non un arresto del demone.

## 8. Verifiche di sicurezza
- Fuzzing di: demuxer lato Rust (parser delle intestazioni NVM2, JSON delle API, URI delle telecamere), argomenti dei processi figlio, parser MQTT e ONVIF.
- Suite del sandbox: il processo di analisi non può aprire socket né leggere fuori dalla cartella dei modelli; il processo FFmpeg non può leggere il vault.
- `cargo audit` e `cargo deny` in CI; revisione OWASP (ASVS livello 2) dell'API prima di ogni fase che aggiunge rotte.
- Prova di cancellazione: dopo `privacy.erase` nessun frammento della persona è recuperabile dagli indici né dal journal.
