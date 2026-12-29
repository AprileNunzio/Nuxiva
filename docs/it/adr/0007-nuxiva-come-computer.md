**[🇮🇹 Italiano]**

# ADR-0007: Nuxiva come un computer, con pannello di controllo, applicativi e account

- **Stato**: Accettato, primo passo implementato in `solar/` (account, passkey per utente, registro applicativi) · **Data**: 2026-12-29

## 1. In parole semplici
Nuxiva si usa come Windows, Ubuntu o macOS: un solo pannello di controllo, programmi che si installano, si avviano, si fermano, si aggiornano e si rimuovono, utenti con i propri accessi. Nessuno apre una shell: l'utente usa soltanto la pagina web del pannello, sempre e solo in HTTPS.

## 2. Decisioni
1. **Pannello unico**: la pagina del pannello (porta 8080 a regime, oggi la porta di Solar) è l'unica interfaccia di gestione. Account, applicativi, aggiornamenti e permessi si gestiscono da lì.
2. **Primo accesso senza shell**: al primo avvio si apre una finestra di 10 minuti, limitata a indirizzi di rete locale (loopback, privati, link-local). In quella finestra la pagina registra la passkey del primo amministratore. Dopo la prima passkey amministratore, la finestra si chiude per sempre: non esistono codici da leggere da file, da `sudo` o da variabili d'ambiente.
3. **Account e gestore identità**: l'amministratore crea account dal pannello; ogni account è associato al gestore identità `nuxiva.local`. Per ogni account il pannello genera un invito monouso (192 bit, valido 24 ore, memorizzato solo come hash) in forma di link. L'utente apre il link e registra la propria passkey WebAuthn (ES256, verifica utente obbligatoria). Rigenerare l'invito annulla il precedente. Eliminare un account cancella le sue passkey e chiude le sue sessioni. L'ultimo amministratore non si elimina.
4. **Applicativi con registro**: ogni funzione è un applicativo con manifest firmato (Ed25519, separazione di dominio), identificativo, versione, tipo (servizio, pagina, libreria) e capacità dichiarate. Il registro verifica la firma contro una chiave fidata prima di installare.
5. **Ciclo di vita**: installa (l'amministratore approva esattamente le capacità dichiarate), avvia, ferma, aggiorna, rimuovi. Ogni aggiornamento crea un punto di ripristino. Gli aggiornamenti sono firmati e con anti-rollback: la versione deve crescere sempre, anche dopo un ripristino. Un aggiornamento che amplia le capacità richiede una nuova approvazione. Gli applicativi di sistema non si aggiornano né si rimuovono dal registro.
6. **Permessi per capacità**: un applicativo fermo non serve dati. La pagina dei widget, il registro nodi, la memoria e il bus eventi rispettano lo stato del registro. Il registro è leggibile da ogni utente autenticato, modificabile solo dagli amministratori. La console Solar non può fermare se stessa.
7. **Solo HTTPS**: vedi `docs/it/solar/09-adr-solo-https.md`. Nessun ascoltatore in chiaro, TLS 1.3.

## 3. Mappa: dove vanno i pezzi esistenti
| Pezzo | Applicativo del registro | Stato |
|---|---|---|
| `solar-console` + `solar-serve` | `solar.console` (servizio di sistema, non fermabile) | Integrato |
| `solar-widgets` e pagina immersiva | `solar.widgets` (pagina) | Integrato, avviabile e fermabile |
| Registro nodi (`solar-nodes`) | `solar.nodes` (servizio) | Integrato, dati nascosti se fermo |
| Memoria e consolidatore | `solar.memory` (libreria) | Integrato |
| Bus eventi | `solar.events` (libreria) | Integrato |
| `solar-plugin` | Installatore: ogni plugin firmato diventa un applicativo | Da fare: collegare il manifest del plugin al registro |
| `solar-fleet` | `solar.fleet` (servizio) | Da fare: richiede persistenza dello stato |
| `admin-os` / `access-core` (8080 attuale) | Il pannello del sistema operativo Nuxiva | Da fare: unificare identità e account con quelli di Solar |

## 4. Limiti attuali
- Il registro è in memoria: gli stati start/stop non sopravvivono al riavvio; non esiste ancora installazione da pacchetto (il codice firmato/verificato e i test ci sono, ma nessuna pagina li usa).
- Il pannello 8080 esistente (Python/React e `admin-os`) non è ancora unificato con Solar: oggi Solar espone il pannello sulla propria porta HTTPS.
- Non verificato con un autenticatore fisico o Windows Hello; solo con un autenticatore virtuale del browser.

## 5. Livello enterprise (aggiornamento 2026-12-29)
- **Audit**: catena di hash BLAKE3 con firma Ed25519 per voce, file append-only con fsync, verifica all'avvio e a richiesta. Una modifica, una cancellazione intermedia o un riordino sono rilevati. Limite: il troncamento della coda non è rilevabile senza un ancoraggio esterno della testa della catena.
- **Permessi**: ruoli più permessi granulari (`users.manage`, `apps.control` o `apps.control:<id>`, `audit.read`, `backup.run`, `metrics.read`, `tls.rotate`). Chi ha solo `users.manage` non crea né elimina amministratori e non modifica permessi. L'accesso è solo con passkey: non esistono password.
- **Ri-autenticazione**: le azioni sensibili richiedono una verifica passkey negli ultimi 5 minuti (configurabile con `SOLAR_REAUTH_SECONDS`); la pagina la richiede da sola.
- **TLS**: certificato di 90 giorni, rotazione manuale dal pannello o automatica sotto i 30 giorni, sostituzione a caldo dal risolutore di certificati senza interrompere le connessioni.
- **Backup**: contenuto cifrato con XChaCha20-Poly1305 e chiave di recupero casuale a 256 bit mostrata una sola volta; il ripristino rifiuta chiavi errate, blob alterati e backup senza amministratore.
- **Osservabilità**: log di accesso JSON senza IP, sessioni, query o nomi; metriche di richieste, errori e latenza nel pannello.
- **Limiti**: 900 richieste al minuto per peer su ogni rotta e 30 tentativi al minuto sui POST.
