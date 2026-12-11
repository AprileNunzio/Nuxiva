# Siti e applicazioni web generati da Nuxiva

Nuxiva costruisce siti e applicazioni web da una descrizione strutturata (pagine e blocchi: presentazione, testo, servizi, galleria, prezzi, domande frequenti, citazioni, contatti). Tutto avviene in locale, in una cartella privata del server; niente viene pubblicato senza l'approvazione di un amministratore nella coda delle approvazioni in uscita.

## Strumenti

| Strumento | Binario nativo | Risultato |
|---|---|---|
| `build_site` | `nuxiva-site` (crate `site-forge`) | Sito statico HTML e CSS senza script, CSP rigida, sitemap e robots |
| `build_webapp` | `nuxiva-webapp` (crate `web-forge`) | Progetto completo in uno dei linguaggi qui sotto |

## Linguaggi di `build_webapp`

| Valore `stack` | Tecnologia | Verifica |
|---|---|---|
| `react_ts` | React 19, TypeScript 7 rigoroso, Vite 8, nginx senza privilegi | `npm install && npm run build` |
| `php` | PHP 8.3 con `declare(strict_types=1)`, FrankenPHP | `sh tests/smoke.sh` |
| `python` | Python 3.13, FastAPI, Pydantic 2 | `pip install -r requirements-dev.txt && pytest -q` |
| `rust` | Rust 2024, axum 0.8, tower-http | `cargo test` |
| `java` | Java 21, Javalin 7, Jackson | `mvn -B test` |

Ogni progetto server espone `GET /api/health` e `POST /api/contact` (JSON validato, campi sconosciuti rifiutati, corpo massimo 16 KB, 5 richieste al minuto per indirizzo) e serve le pagine con Content-Security-Policy, HSTS, `nosniff`, Referrer-Policy, Permissions-Policy e politiche cross-origin. I Dockerfile usano immagini minime e un utente senza privilegi.

## Garanzie

- Testi sempre escapati; link ammessi solo verso pagine del sito, ancore, `https://`, `mailto:` e `tel:`.
- Nomi di progetto e percorsi dei file validati; i file vengono creati solo in una cartella vuota, senza seguire collegamenti simbolici.
- I cinque modelli di progetto sono stati compilati e collaudati con le toolchain reali prima del rilascio.
- Le dipendenze dei progetti generati sono versioni fissate; vengono scaricate solo quando si compila il progetto, non fanno parte di Nuxiva.
