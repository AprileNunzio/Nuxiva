# Scansione dei contenuti

Ogni richiesta POST, PUT o PATCH con file (multipart, archivi, PDF, documenti Office, eseguibili) viene bufferizzata fino a 32 MB e analizzata prima di raggiungere l'applicazione. Budget globale di 128 MB: oltre risponde 503.

- Motore nativo `nuxiva-scan` (Rust): tipo reale del file contro estensione, doppia estensione, macro VBA, script nei PDF, zip-slip, archivi bomba, script che scaricano ed eseguono, HTML nascosto.
- Antivirus ClamAV opzionale, interrogato dal socket locale come processo separato. Installazione con lo step `45-antivirus.sh`, disattivabile con `NUXIVA_ANTIVIRUS=0`.
- File malevoli: risposta 422 `security.content_blocked` e quarantena in `STATE_DIR/quarantine` (0700, al massimo 50 elementi e 256 MB). I sospetti sono registrati come avvisi e lasciati passare.
- API admin: `GET /api/firewall/scan`, `DELETE /api/firewall/scan/quarantine/{id}`.

Limiti: i corpi JSON o base64 non sono analizzati; i documenti non vengono riscritti, ma messi in quarantena.
