# Porte separate e HTTPS automatico

## Separazione

| Porta | Chi la usa | Cosa serve |
| --- | --- | --- |
| 80 | display, schermi, nodi in rete locale | solo l'applicazione pubblica |
| 443 | display e schermi in HTTPS | solo l'applicazione pubblica |
| 8080 | amministratori | solo il desktop di amministrazione, API admin e server MCP |

- La porta pubblica non monta più `/admin`: qualunque richiesta a `/admin/...` su 80 o 443 risponde 404.
- Nessuna rotta pubblica richiede una sessione di amministratore (verificato da `tests/test_port_separation.py`).
- Le modifiche dello store (repository, installazioni, rimozioni) esistono solo sulla 8080.
- Sulla 8080 le richieste che modificano qualcosa devono arrivare dalla stessa origine esatta (schema, nome e porta): una pagina servita dalla 80 o dalla 443 non può inviare comandi alla 8080 anche se il nome della macchina è lo stesso.

Un tecnico può quindi chiudere la 8080 sul router o sul firewall perimetrale senza toccare il display.

## Firewall

- Firewall di base: 22, 80 e 443 aperti; la 8080 accetta connessioni solo da reti private e VPN (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16, 100.64.0.0/10, fc00::/7, fe80::/10). Con `NUXIVA_ADMIN_REMOTE=1` la 8080 torna aperta a tutti, sconsigliato.
- Firewall di Nuxiva in modalità protezione o blocco totale: le porte in `private_ports` (predefinita la 8080) scartano ogni connessione che non arriva da reti private o VPN; gli indirizzi fidati passano comunque.

## HTTPS sulla 8080

- La 8080 accetta sulla stessa porta sia TLS sia HTTP in chiaro: il primo byte della connessione decide.
- Una connessione TLS viene servita in HTTPS con il certificato del server.
- Una richiesta in chiaro dalla rete riceve un redirect 308 verso `https://<host>:8080/...` con lo stesso percorso.
- Le richieste in chiaro da `127.0.0.1` (servizi interni, `nuxivactl`, riparazione) restano servite in HTTP locale.
- Con `NUXIVA_FORCE_HTTPS=0` il chiaro dalla rete resta accettato, sconsigliato.

## Certificato automatico

- Al primo avvio Nuxiva crea un'autorità locale (ECDSA P-256, 10 anni) e un certificato del server (397 giorni) con tutti i nomi e gli indirizzi IP della macchina, in `/var/lib/nuxiva/tls`.
- Ogni ora controlla nomi, indirizzi e scadenza: se cambia l'IP o mancano meno di 30 giorni, il certificato viene rigenerato e ricaricato senza riavvio.
- L'impronta SHA-256 viene scritta nel registro all'avvio e a ogni rinnovo, per confrontarla con quella mostrata dal browser.
- Per eliminare l'avviso del browser installa l'autorità locale scaricandola da `/nuxiva-ca.crt` sulla porta pubblica.

## TLS rinforzato

Vale per la 443 e per la 8080: solo TLS 1.2 e 1.3, solo scambio ECDHE con AES-GCM o ChaCha20-Poly1305, niente compressione, niente rinegoziazione, niente ticket di sessione, ALPN `http/1.1`, intestazione `Server` rimossa, HSTS sulle risposte HTTPS. Le connessioni che non completano l'handshake o non inviano dati entro 10 secondi vengono chiuse, con al massimo 256 connessioni in attesa per porta.

## Client MCP

I client MCP in rete usano `https://<host>:8080/mcp` e devono fidarsi dell'autorità locale (`/nuxiva-ca.crt`).
