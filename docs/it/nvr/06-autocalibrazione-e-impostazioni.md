# NVR Argo 06: autocalibrazione e impostazioni indipendenti

Decisioni prese per conto di Nunzio: l'hardware dell'utente è sconosciuto, quindi Argo si adatta da solo; l'NVR ha un proprio sistema di impostazioni, separato dal resto di Nuxiva al 100%. Questo file ha precedenza sui punti corrispondenti degli altri documenti.

## 1. Autocalibrazione
Obiettivo: dopo l'installazione l'utente aggiunge le telecamere e tutto funziona al meglio possibile, senza scegliere modelli, cadenze o provider.

### 1.1 Sonda iniziale (`nvr-calibrate`)
Al primo avvio, e poi dopo ogni cambio hardware rilevato, una sonda a bassa priorità misura, senza fidarsi dei nomi dichiarati:
- CPU: core, frequenza sostenuta, istruzioni vettoriali disponibili, test di velocità su un'inferenza breve;
- memoria libera e pressione;
- GPU, NPU e decodificatori hardware: presenza, e prova reale di decodifica e di inferenza con un piccolo modello di collaudo;
- dischi: capacità libera, velocità di scrittura sequenziale misurata, tipo (SSD, HDD, rete), volumi separabili;
- rete: banda verso ogni telecamera e verso i client;
- alimentazione: portatile a batteria o fisso, per scegliere la modalità di risparmio.
Il risultato è una **scheda hardware** firmata e datata (estensione di `cam-hwscan`), mostrata all'utente in parole semplici («Può analizzare 6 telecamere con rilevamento persone»).

### 1.2 Profilo automatico
Dalla scheda e dalle telecamere dichiarate il sistema sceglie, per ogni telecamera: risoluzione e cadenza dell'analisi, modello (leggero, standard, pesante), provider (GPU, NPU, CPU quantizzata, offload), segmenti, qualità della diretta. Se le risorse non bastano per tutte, assegna l'IA alle telecamere più utili (ingressi e passaggi prima delle stanze interne) e lo spiega; la registrazione resta sempre per tutte.

### 1.3 Taratura continua a ciclo chiuso
- Il controllore di `04` osserva carico, coda, latenza e fotogrammi persi e regola cadenza, risoluzione e provider con isteresi.
- Ogni telecamera si calibra da sola: soglia del cancello di movimento in base al rumore della scena, orari di quiete, effetto notte e infrarossi, luci che si accendono, vento e pioggia.
- Suggerimenti di maschere: zone che generano ripetutamente eventi inutili (albero, strada) vengono proposte come maschere o zone di esclusione; l'utente accetta con un tocco, nulla cambia di nascosto.
- Taratura delle soglie dal feedback: «falso allarme» e «mancato» dall'elenco eventi correggono le soglie entro limiti di sicurezza (mai sotto un minimo per le persone).
- Nuova calibrazione completa automatica dopo aggiornamenti, cambio disco o GPU, o degrado misurato; mai durante una registrazione critica.

### 1.4 Garanzie
- La registrazione ha priorità assoluta e non dipende dalla calibrazione: se la sonda fallisce si parte con il profilo più prudente (solo registrazione e movimento).
- Ogni scelta automatica è registrata nel registro di audit con motivo; l'utente può vedere «perché» e può bloccare un valore (il valore bloccato non viene più toccato).
- La sonda non invia nulla fuori dal dispositivo; i modelli di collaudo sono inclusi o scaricati con scheda verificata.
- Modalità semplice (predefinita) con tre soli comandi: *Equilibrato*, *Risparmio*, *Massima accuratezza*; il resto sta in una sezione avanzata.

### 1.5 Criteri di accettazione
Su cinque profili di prova (portatile senza GPU con 4 GB, mini PC a 4 core, PC con GPU integrata, PC con GPU dedicata, Raspberry Pi 5) la calibrazione completa termina entro 3 minuti, non supera i budget di `04`, non fa perdere fotogrammi di registrazione, e il numero di telecamere con IA scelto dal sistema regge 24 ore di prova senza intervento.

## 2. Impostazioni NVR indipendenti al 100%
### 2.1 Principio
L'NVR possiede le proprie impostazioni, i propri dati e le proprie chiavi. Nessun valore dell'NVR è letto o scritto dalle impostazioni generali di Nuxiva, e il suo funzionamento non dipende da esse.

### 2.2 Cosa significa in concreto
- **Archivio impostazioni proprio**: un file cifrato e versionato nella radice dati dell'NVR (`nvrd`), con schema, migrazioni e valori predefiniti propri; modifiche atomiche e copia di sicurezza automatica prima di ogni migrazione.
- **Chiavi proprie**: la gerarchia di `03` ha una chiave principale NVR separata; ruotarla o cancellarla non tocca altro, e viceversa.
- **Utenti e ruoli propri**: ruoli NVR (viewer, operator, admin, agent) assegnabili per telecamera, scollegati dai ruoli del resto di Nuxiva; l'integrazione con l'identità di Nuxiva è un provider opzionale di accesso, non una dipendenza.
- **Percorsi propri**: radice dei dati, volumi caldo e freddo, quote, tutto configurabile solo dall'NVR.
- **Lingue e unità proprie**: l'NVR ha il suo selettore di lingua e formato, con fallback automatico a quella del sistema solo come valore iniziale.
- **Esecuzione autonoma**: il demone `nuxiva-nvrd` e `nvr-api` partono e funzionano anche se il resto di Nuxiva è spento o in aggiornamento; registrazione, eventi e riproduzione locale non si fermano.
- **Esportazione e ripristino**: le impostazioni NVR si esportano e importano da sole (file cifrato con password), senza includere il resto della configurazione.
- **Contratto con il resto di Nuxiva**: solo interfacce esplicite e facoltative (bus eventi, MCP, notifiche), tutte spegnibili da un interruttore unico «Integrazione con Nuxiva» che, se spento, lascia l'NVR pienamente utilizzabile.
- **Pannello dedicato**: nell'interfaccia, sezione `videosorveglianza/impostazioni/` con modalità semplice e avanzata, ricerca delle opzioni, ripristino dei predefiniti per sezione, ogni testo in chiave i18n.

### 2.3 Gruppi di impostazioni
Dispositivo e autocalibrazione; telecamere; registrazione e conservazione; rilevamento e modelli; privacy e consensi; notifiche e integrazioni; accesso e ruoli; salute e manutenzione; esportazione e backup.

### 2.4 Criteri di accettazione
- Con i processi generali di Nuxiva fermati, l'NVR registra, rileva, mostra la riproduzione e genera notifiche locali.
- Eliminando tutta la configurazione generale di Nuxiva l'NVR non cambia comportamento; eliminando quella dell'NVR il resto di Nuxiva non cambia.
- Test di dipendenza in CI: il crate delle impostazioni NVR non importa crate di configurazione generale (verificato da `cargo deny` e da un test sul grafo delle dipendenze).
- Migrazione da impostazioni attuali (`percezione/cameras/options`, `nvr_engine`) in un passo guidato, reversibile e senza perdita.

## 3. Impatto sulle fasi
- **Fase 0**: aggiunge sonda `nvr-calibrate`, scheda hardware e profili di prova.
- **Fase 1**: archivio impostazioni NVR indipendente, ruoli NVR, migrazione dalle opzioni attuali.
- **Fase 3**: scelta automatica di modello e provider dalla scheda hardware.
- **Fase 5**: suggerimento automatico di maschere e taratura delle soglie dal feedback.
- **Fase 7**: pannello impostazioni con modalità semplice e avanzata.
- **Fase 8**: controllore adattivo completo e ricalibrazione su cambio hardware.
Le scelte aperte della sezione 6 di `05` sono chiuse con le raccomandazioni indicate.
