# Piano: Nuxiva Solar app nativa completa

Stato di partenza: l'app Slint mostra progetti e chat. L'API, la guardia, i lavori, gli agenti, il bridge e la fabbrica esistono già nei crate ma non hanno schermate. Questo piano colma il divario in fasi, un commit per fase su beta, ognuna con test locali e CI verde prima della successiva.

## Principi
- Nativa Windows: Slint con rendering software o GPU, nessun browser incorporato, finestra con titolo, icona di notifica e collegamenti propri.
- Ogni schermata parla solo con `solar-api` tramite il controller; nessuna logica di sicurezza nella UI.
- Testo solo con chiavi i18n (it, en, fr, es), layout compatto sotto 720 px, area sicura e dimensioni di tocco da 44 px.
- Errori mostrati con chiave tradotta e dettaglio tecnico separato; mai ignorati.

## Fasi
1. **Struttura dell'app**: barra di navigazione (progetti, chat, consensi, lavori, agenti, strumenti, accessi, impostazioni), tema chiaro/scuro, stato globale del controller, gestore globale degli errori, allineamento con le correzioni del collaudo (campo nome, errori, nessuna finestra console).
2. **Consensi e audit**: coda dei consensi in attesa con scelta una volta/sessione/progetto, ritardo di conferma e scadenza per i critici, registro di audit con verifica della catena.
3. **Lavori in background**: elenco, stato, priorità, notturno, annulla/riprendi con conferma, notifiche; collegamento di `solar-jobs` all'API (`job.*`) e al processo residente nell'area di notifica per utente.
4. **Modello reale**: porta `ModelClient` verso il cervello del server Nuxiva e verso un modello locale (Ollama), chiavi nel vault, uscita di rete solo verso host consentiti, risposte in streaming nella chat, scelta del modello e del limite di budget.
5. **Agenti e piani**: esecuzione del ciclo agente con strumenti dell'API, vista dei passi del piano, approvazioni per i passi con rischio da File in su, orchestratore con più agenti.
6. **Strumenti e skill**: registro di skill con manifesto, permessi dichiarati e firma; client MCP verso server esterni; elenco strumenti con attivazione per progetto; integrazioni AutoCAD, ArchiCAD, Blender e altre dal bridge.
7. **Accessi**: connessioni e account, token di sessione API/MCP con ambiti e scadenza, host di rete consentiti, concessioni per progetto con revoca.
8. **Fabbrica e file**: creazione guidata da profilo (web, database, Windows, Android, ChromeOS, script, 3D), esplora file del progetto, editor di testo con salvataggio atomico, esecuzione di build e test con output in tempo reale.
9. **Impostazioni e rifinitura**: lingua, tema, cartella dati, modalità sandbox o diretta per progetto con avviso, esporta/elimina i dati dell'utente, accessibilità da tastiera e lettore schermo, prove di layout a 360, 768, 1280 e 1920 px.

## Verifica per ogni fase
`cargo fmt`, clippy `-D warnings`, test del workspace, controllo incrociato Windows, controlli `scripts/ci`, nota di rilascio, CI verde su beta; su main solo con il via libera di Nunzio.
