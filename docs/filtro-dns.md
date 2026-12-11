# Filtro DNS proprietario

Il filtro DNS di Nuxiva risponde alle richieste dei dispositivi di casa o dell'azienda e blocca pubblicità, tracker, siti di phishing e domini che diffondono virus prima ancora che la pagina venga scaricata. È un motore scritto in Rust (`native/crates/dns-shield`, servizio `nuxiva-dns`) gestito dalla sezione Firewall.

## Come si usa

1. Dalla sezione Firewall apri il filtro DNS, scegli gli elenchi da attivare (pubblicità e tracker, siti che diffondono virus) e accendi il servizio.
2. Nel router imposta come server DNS l'indirizzo del computer Nuxiva, oppure imposta il DNS solo sui dispositivi da proteggere.
3. In "Prova un indirizzo" verifichi subito se un dominio viene bloccato.

Gli utenti avanzati possono aggiungere elenchi propri (solo indirizzi https pubblici), domini sempre consentiti o sempre bloccati, reti ammesse, server DNS a monte, modalità di blocco e limiti di richieste.

## Cosa fa

- Blocco per dominio e sottodomini, con elenchi in formato hosts, domini semplici e regole `||dominio^`; un dominio consentito vince sempre su uno bloccato.
- Ispezione dei CNAME: un tracker nascosto dietro un nome innocuo viene bloccato come il tracker stesso.
- Protezione dal rebinding: un sito pubblico che risponde con un indirizzo di casa o dell'azienda viene rifiutato.
- Risposte ai blocchi a scelta: dominio inesistente, indirizzo nullo oppure rifiuto.
- Cache con scadenze rispettate e riscritte, limite di richieste per dispositivo, risposte troncate quando superano i limiti UDP.
- Risponde solo alle reti private e alle VPN (mai a Internet), rifiuta le richieste ANY e le classi non standard, ignora i pacchetti malformati.
- Statistiche e ultime richieste in `/var/lib/nuxiva-dns/stats.json` (le richieste per nome si possono spegnere), nessun invio all'esterno.
- Si ricarica da solo quando cambiano le impostazioni, senza interrompere il servizio.

## Sicurezza del servizio

Utente di sistema dedicato senza privilegi, solo la capacità di usare la porta 53, filesystem in sola lettura, nessuna rete oltre IPv4 e IPv6, memoria limitata. La porta 53 è raggiungibile solo da reti private, sia nel firewall di base sia in quello di Nuxiva. Se il sistema usa un risolutore sulla 53, viene liberata la porta all'accensione e ripristinata allo spegnimento.

## Limiti

I server DNS a monte sono interrogati in chiaro sulla porta 53. Il DNS cifrato verso i server a monte richiede una libreria TLS dedicata e non fa parte di questa versione.
