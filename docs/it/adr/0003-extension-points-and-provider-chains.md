[🇬🇧 English](../../en/adr/0003-extension-points-and-provider-chains.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/adr/0003-extension-points-and-provider-chains.md) · [🇪🇸 Español](../../es/adr/0003-extension-points-and-provider-chains.md)

# ADR-0003: Punti di estensione, catene di provider e repository esterne

- **Stato**: Accettato, passi 1-4 implementati · **Data**: 2026-12-16

## 1. In parole semplici (per tutti)
Ogni parte di Nuxiva che si può fare in più modi (un widget, una fonte dati, un tool, un agente, un metodo di ragionamento, un algoritmo come il riconoscimento targhe) diventa uno **slot**. Ogni slot contiene un elenco ordinato di **provider**: prima il default, poi tutti i fallback che vuoi. Gestisci gli elenchi dalla pagina amministrativa sulla porta `8080`. Chiunque può pubblicare i propri provider in una repository esterna e tu puoi installarli a tuo rischio. Nuxiva funziona completamente da solo, senza nessuna repository.

## 2. Decisione
- **Un solo concetto**: il punto di estensione (slot) con un contratto tipizzato di ingresso e uscita. Gli slot anatomici esistenti diventano il primo tipo di slot.
- **Un solo formato di pacchetto**: una cartella con manifest (`manifest.toml`), distribuibile come archivio `.nxpkg` firmato oppure installabile da una release GitHub identificata da un tag **e** da un hash di commit verificato.
- **Catene di provider**: ogni slot salva una catena ordinata (default, fallback 1..N). Il dispatcher la percorre in caso di errore, timeout o output rifiutato e registra statistiche per provider. Oggi ripiega solo su un unico default.
- **Repository esterne**: una repository pubblica un indice firmato (pacchetti, versioni, hash, firmatari). Nuxiva lo scarica, lo verifica e lo mette in cache. L'utente installa, configura e ordina i provider dalla `8080`.
- **Configurazione dalla `8080`**: scelta del provider per slot, parametri, API aggiuntive e cambio di provider. Le chiavi API stanno solo nel vault cifrato.

## 3. Stato attuale nel codice
- Slot anatomici con algoritmo attivo e default: `installer_wizard/backend/anatomy_scanner.py`; selezione, profili, Auto-Fit e test di conformità in `anatomy_api.py`.
- Fallback a un solo livello con timeout: `anatomy_dispatcher.py`.
- Verifica `.nxpkg` (checksum, firma Ed25519, impronta del firmatario, permessi dichiarati, percorsi sicuri, installazione atomica): `nxpkg.py`.
- Repository dello Store (URL, stato attivo, elenco pacchetti in cache): `agenti/infrastruttura/store/repositories.py`.
- Widget, agenti e skill hanno una scoperta propria (per esempio `widget/<id>/widget.json`) fuori dal modello a slot.

## 4. Lacune
1. Solo gli algoritmi anatomici sono sostituibili. Widget, fonti, tool, agenti e ragionamenti non hanno slot né catena di fallback.
2. Il fallback ha un solo livello.
3. Le repository non sono un indice remoto verificato: mancano indice firmato, versioni e aggiornamenti.
4. Manca una scelta di fiducia per gli autori e la distinzione tra pacchetti ufficiali, fidati e non fidati nel flusso di installazione.
5. I permessi di rete coprono solo gli algoritmi; widget e fonti non dichiarano host.
6. Manca un posto unico per configurazione e credenziali dei provider.

## 5. Modello di sicurezza
**Principi**: negare di default, privilegio minimo, ogni artefatto esterno verificato prima dell'uso, ogni modifica registrata nel ledger della mesh; le leggi immutabili e i controlli di sicurezza non sono mai aggirabili da un pacchetto né dall'utente.

### 5.1 Livelli di fiducia
| Livello | Significato | Flusso di installazione |
| :--- | :--- | :--- |
| Ufficiale | Firmato con la chiave Nuxiva distribuita col sistema | Normale |
| Autore fidato | Firmato da una chiave che l'amministratore ha scelto di fidare (impronta mostrata) | Revisione dei permessi |
| Non fidato | Non firmato o firmatario sconosciuto | Avviso di rischio esplicito, conferma digitata, disattivato di default |

### 5.2 Minacce e contromisure
| Minaccia | Contromisura | Coperta oggi |
| :--- | :--- | :--- |
| Pacchetto malevolo o manomesso (supply chain) | Checksum SHA-256 obbligatori, firma Ed25519 verificata su elenco di firmatari fidati, hash di commit fissato per le installazioni GitHub, nessun aggiornamento automatico senza revisione | Checksum, firma e percorsi sì; l'elenco dei firmatari fidati non è applicato dall'endpoint di installazione |
| Repository malevola | Indice firmato, interruttore per repository, limiti di dimensione e numero, nessuna esecuzione durante il download dell'indice | Parziale |
| SSRF e uscita di rete non controllata | Risolvere e validare l'IP di destinazione dopo il DNS, rifiutare loopback, reti private, link-local e metadata, nessun redirect verso altri host, elenco host consentiti per provider tramite il proxy di uscita Rust | Solo due host metadata bloccati |
| Escalation di privilegi dalla `8080` | Controllo del ruolo admin più permesso granulare per installazioni e cambi di provider, riautenticazione per azioni a rischio, voce nel ledger per ogni modifica | Controllo admin, header CSRF e ledger sì; nessuna riautenticazione |
| Autenticazione debole e CSRF | Cookie di sessione `HttpOnly`, `SameSite`, `Secure`; header personalizzato su ogni modifica di stato; controllo Origin; limitazione dei tentativi e blocco | Flag del cookie e header personalizzato sì; controllo Origin solo nelle rotte di setup |
| Perdita di segreti e chiavi API | Cifratura nel vault, mai nei log, mai restituite al browser, mai passate a provider non fidati tranne quello a cui appartengono | Il vault esiste; gestione delle chiavi per provider da definire |
| Rollback e downgrade | La versione deve crescere salvo conferma dell'admin, versione precedente conservata per rollback in un clic, indice firmato con versione minima | Nessun controllo di versione; backup eliminato subito dopo l'installazione |
| Denial of service | Limiti di dimensione compressa e decompressa, limite al numero di file, timeout per provider, limiti di CPU e memoria, tetto alla concorrenza, circuit breaker dopo errori ripetuti | Limite di dimensione compressa e timeout; nessun limite decompresso, i thread scaduti continuano a girare |
| Esecuzione di codice nel server | Il codice di terzi gira in un processo separato con sandbox (gVisor/Firecracker), mai nel processo del supervisor | Solo audit statico AST, il codice gira nel processo |
| Attuatori fisici | I pacchetti non possono comandare attuatori nei domini senses, mind e immune; i provider con attuatori richiedono un'approvazione esplicita separata | Regola per dominio presente |

### 5.3 Debolezze già presenti nel codice (solo elenco, nulla è stato modificato)
1. `POST /api/anatomy/algorithms/install` chiama `install_nxpkg` senza elenco di firmatari fidati e senza imporre la firma: i pacchetti non firmati si installano, e un pacchetto firmato con una qualsiasi chiave inclusa nell'archivio risulta fidato.
2. Il Python di terzi viene eseguito nel processo del supervisor (`exec_module`) dopo il solo controllo statico AST. Il controllo è aggirabile (per esempio accesso per attributo ai builtin o `importlib`) e il codice a livello di modulo gira prima che il timeout si applichi.
3. Un algoritmo scaduto continua a girare nel suo thread, quindi chiamate ripetute possono esaurire i quattro worker.
4. La validazione dell'URL della repository accetta `http` e `file` e blocca solo due host metadata. Loopback, reti private, DNS rebinding e redirect non sono gestiti, e l'elenco dei pacchetti viene accettato dal corpo della richiesta del client.
5. L'estrazione controlla la dimensione del caricamento compresso ma non quella decompressa né il numero di file (zip bomb).
6. Reinstallare un pacchetto sovrascrive la versione precedente senza confronto di versione, e il backup viene eliminato subito.
7. Il controllo Origin è applicato nelle rotte di setup ma non in `require_admin`, che si affida solo a `SameSite=Lax` e all'header personalizzato.
8. Le installazioni scrivono nel ledger, ma non viene chiesta una riautenticazione prima di installare codice.

## 6. Ordine di implementazione
1. Approvare il manifest e il contratto di slot (questo documento).
2. Catene di provider a più livelli nel dispatcher e nello stato utente salvato.
3. Pagina Provider della `8080`: ordine di default e fallback per gli slot esistenti, ANPR incluso.
4. Indice di repository firmato, versioni, schermata di fiducia dei firmatari, installazione da release GitHub con hash di commit.
5. Permessi di rete per provider tramite il proxy di uscita (sblocca i widget di pollini e trasporti della issue #76).
6. Esecuzione in processo separato con sandbox per il codice di terzi e correzione dei punti della sezione 5.3.
7. Portare widget, fonti, tool, agenti e ragionamenti sotto gli slot, un'area per volta.
