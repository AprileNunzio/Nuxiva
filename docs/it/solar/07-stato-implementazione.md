# Stato di implementazione e scostamenti dal piano

Questo documento registra cosa è stato realizzato in `solar/` e dove l'implementazione differisce dai documenti 01-06.

## Crate realizzati

| Crate | Ruolo |
|---|---|
| `solar-domain` | Errori con chiavi i18n, identificatori, porte `Clock` ed `Entropy`, progetti e messaggi |
| `solar-system` | Orologio e entropia del sistema operativo |
| `solar-vault` | Cifratura XChaCha20-Poly1305 con dati associati |
| `solar-projects` | Cartelle separate per progetto, accesso ai file confinato, scritture atomiche |
| `solar-chat` | Conversazioni cifrate append-only con rilevamento di manomissioni e riordini |
| `solar-guard` | Capacità tipizzate, rischio, consensi, concessioni, catena di audit con hash |
| `solar-api` | JSON-RPC 2.0, sessioni a token con ambiti, broker dei consensi, esecuzione, bridge |
| `solar-mcp` | Server MCP con 8 strumenti, sessione esterna senza ambiti Consent e Admin |
| `solar-exec` | Specifiche di esecuzione, limiti, piani per script, shell e installazioni pinnate |
| `solar-winsys` | AppContainer, Job Object, ACL, DPAPI, lingua utente (unico crate con `unsafe`) |
| `solar-jobs` | Lavori in background a eventi, priorità, notturno, riavvio con ripresa confermata |
| `solar-agents` | Prompt con segmenti di fiducia, ciclo agente con budget, piani a DAG con approvazioni |
| `solar-bridge` | Adattatore verso `app-bridge` (AutoCAD, ArchiCAD, Blender, FreeCAD, Godot, FFmpeg, Unity, Unreal, Krita) |
| `solar-templates` | Fabbrica di progetti: 8 profili validati con scheletri |
| `solar-shell` | Guscio Slint responsive, chiavi i18n it/en/fr/es, chiave DPAPI per utente Windows |
| `solar-node`, `solar-registry`, `solar-pairing`, `solar-router` | Nodi: contratti, registro e scoperta, associazione e canale sicuro, misure e router (ADR-0006) |
| `solar-people`, `solar-audio`, `solar-profiles`, `solar-safety`, `solar-standby`, `solar-gate` | Persone e bambini, audio dal nodo più vicino, profili comunitari, sicurezza fisica, coordinatore di riserva, cancello di architettura |

## Scostamenti dal piano

- Il motore dei lavori è proprio (`solar-jobs`) e non riusa `taskq-core`; la catena di audit è propria e non riusa `mcp-core`. Motivo: confini di dipendenza più stretti e nessun legame con il server.
- L'ambiente degli script in AppContainer richiede `LOCALAPPDATA` (cartella locale al progetto) e `PATH` limitato a System32.
- Le app esterne (AutoCAD, ArchiCAD, 3D) sono avviate con l'identità dell'utente sotto le concessioni di `app-bridge`, non dentro l'AppContainer, perché non funzionano in un contenitore. Ogni operazione richiede un consenso `Personal`.
- Il client MCP verso server esterni non è ancora realizzato; è realizzato il server MCP.
- Il demone per utente all'accesso a Windows non è ancora realizzato: i lavori in background funzionano nel processo del guscio.
- La modalità di esecuzione agentica collegata a un modello reale non è ancora collegata: il ciclo agente è provato con un modello simulato.
- Il guscio visualizza progetti e chat; le superfici per consensi, lavori e fabbrica sono esposte dall'API ma non ancora disegnate.

## Installer

Un solo installer. Se la compilazione trova `cargo`, `build.ps1` compila `nuxiva-solar.exe` con CRT statico e `installer.iss` installa sempre l'intero pacchetto: chat volante e Nuxiva Solar. I dati di Solar sono in `%LOCALAPPDATA%\Nuxiva\Solar` e la chiave è protetta con DPAPI dell'utente Windows corrente: ogni account ha la propria istanza indipendente.

## Verifica locale

Dalla cartella `solar/`: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features --no-fail-fast`. Per il codice Windows da Linux: `cargo clippy --target x86_64-pc-windows-msvc -p nuxiva-solar-winsys -p nuxiva-solar-shell --all-targets -- -D warnings`.
