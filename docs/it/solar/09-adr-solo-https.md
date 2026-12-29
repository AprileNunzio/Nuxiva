# ADR: Nuxiva Solar lavora solo in HTTPS

Stato: accettata. Regola del progetto: nessun servizio di Solar espone HTTP in chiaro, né in LAN né in prova.

## Decisione
- `solar-serve` accetta solo connessioni TLS 1.3 (rustls). Non esiste alcun listener HTTP, nemmeno per un redirect, e non esiste alcun interruttore per disattivare TLS.
- Il certificato è autogenerato al primo avvio (`tls-cert.pem`, `tls-key.pem` nella cartella di stato, chiave con permessi 0600 su Unix) e riutilizzato agli avvii successivi. I nomi coperti sono l'identificativo del relying party, l'IP di bind e quelli in `SOLAR_TLS_NAMES`.
- L'accesso usa WebAuthn (passkey, ES256, verifica utente obbligatoria). Il codice di registrazione (`SOLAR_ENROLL_CODE`, almeno 16 caratteri) serve solo a registrare il primo dispositivo.
- WebAuthn non accetta indirizzi IP come identificativo: da LAN si usa un nome (`SOLAR_RP_ID`, ad esempio `nuxiva`) e `SOLAR_ORIGIN` deve coincidere con l'indirizzo digitato nel browser.
- L'indirizzo di bind deve essere privato (`BindPolicy`); la porta va aperta nel firewall solo per la rete locale.

## Verifica automatica
Il test `plain_http_is_never_answered` in `solar/crates/solar-serve` apre una connessione in chiaro e fallisce se la risposta contiene HTTP. Il test `tls_material_is_created_once_and_reused` controlla la persistenza del certificato.

## Limiti
Certificato autofirmato: il browser mostra un avviso finché il certificato non viene considerato attendibile sul dispositivo. Il provider crittografico `ring` non offre scambio di chiavi post-quantistico.
