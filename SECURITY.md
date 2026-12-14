# Security Policy

*Riepilogo in italiano in fondo al documento.*

Nuxiva OS runs on a home server with access to microphones, cameras, files, smart-home devices and a shell, and
it can be driven by external assistants over MCP. Security is therefore a design requirement, not an
afterthought: the project follows a **zero-trust** model in which every endpoint, tool call and input is
authenticated, validated and, when it can change the real world, confirmed **in code** (never only in a prompt).
A summary is in the [README, section 5](README.md#5-security-model).

## Supported versions

Security fixes are applied to the current major version. Installations update themselves from `main`, and only
to commits whose CI run is green, so a fix normally reaches every installation within minutes of being merged.

| Version | Supported |
| :--- | :---: |
| 5.x (`main`) | :white_check_mark: |
| 4.x and earlier | :x: |

## Reporting a vulnerability

**Please do not open a public issue, discussion or pull request for a security problem.**

Report it privately through one of these channels:

1. **GitHub private vulnerability reporting**: *Security → Report a vulnerability* on the repository page
   (when enabled for the repository).
2. **E-mail**: `security@nunziotech.com`, or `aprilenunzio88@gmail.com` if you get no reply.
   Use the subject *Nuxiva security report*. If you need an encrypted channel, say so in a first message without
   technical details and one will be arranged.

Please include, as far as you can:

- the affected component and version (`nuxivactl version`, or the commit shown by `/api/state`);
- a description of the issue and its impact (what an attacker gains, and what access is required);
- clear reproduction steps or a proof of concept, and the configuration involved (for example the MCP token
  level, the `NUXIVA_AGENT_ACCESS` value, relevant environment variables);
- relevant logs, with secrets, tokens and personal data removed;
- whether you intend to publish your findings, and when.

### What to expect

| Step | Target |
| :--- | :--- |
| Acknowledgement of your report | within **3 working days** |
| Initial assessment and severity (CVSS) | within **7 days** |
| Fix for a *critical* issue | as soon as possible, target **7 days** |
| Fix for a *high* issue | target **14 days** |
| Fix for a *medium* issue | target **30 days** |
| Fix for a *low* issue | next regular release |
| Public advisory | after the fix is released, in agreement with you |

These are targets for a small team, not guarantees; you will be told if one cannot be met and why. We follow
**coordinated disclosure**: please give us a reasonable time to fix the issue before publishing, up to **90
days** from the report. Reporters are credited in the advisory unless they prefer to stay anonymous. A GitHub
Security Advisory (and a CVE, when appropriate) is published for confirmed vulnerabilities. There is no bug
bounty program.

### Safe harbor

We will not take legal action against, and will not ask the authorities to pursue, people who research and
report vulnerabilities in good faith under this policy. Good faith means: testing only on installations you own
or are explicitly authorized to test, not accessing or keeping more data than needed to show the problem, not
degrading the service for others, not using social engineering or physical attacks, and giving us time to fix
the issue before disclosure.

## Scope

In scope:

- the supervisor and its two web applications (display on port 80, admin panel on port 8080), authentication,
  sessions and the anti-CSRF protection;
- the **MCP server** (`/mcp`), its tokens, access levels, origin check, rate limits and audit log, and the **MCP
  client** (connections to external servers);
- tools, agent delegation, the forge (tools, widgets and features created by Nuxiva) and the understanding layer;
- node pairing, node tokens and the satellite agents;
- Nuxiva Core (`server/`), the sandbox broker (`sandbox_broker/`) and the isolation of generated code;
- the music server (signed media URLs, share links, the compatible `/rest` API), the whiteboard, the camera
  streams, the camera setup wizard and the NVR recording engine (`nuxiva-nvrd`);
- the software connectors (`nuxiva-app-bridge`), the DNS filter and the upload scanner;
- the installer, the update mechanism and the rollback logic (supply chain of the installation itself);
- secrets handling: sealed files, the cloud vault, `nuxiva.env` permissions.

Out of scope (unless you can show a concrete security impact):

- social engineering, physical access to the server, and attacks that require an already-compromised admin
  account or a token created by the administrator with full access acting as intended;
- volumetric denial of service, and findings against third-party services Nuxiva can be connected to;
- vulnerabilities in dependencies without a demonstrated way to exploit them in Nuxiva;
- missing best-practice headers or settings with no practical impact;
- behavior that only appears after an administrator deliberately lowers a protection (for example
  `NUXIVA_UPDATE_REQUIRE_CI=0`, or marking an external MCP server as trusted).

## Security model in brief

| Area | What the project does |
| :--- | :--- |
| Access | Admin panel behind PAM with system admin groups, lockout after repeated failures, signed 12-hour sessions, anti-CSRF header on every change |
| Secrets | Files with `600` permissions, API keys and tokens in Fernet-sealed files, secrets never returned by the API; MCP tokens stored only as SHA-256 digests |
| MCP | Bearer tokens, two access levels, confirmation required in code for sensitive tools, origin check, rate limits, audit trail; external servers untrusted by default and their replies treated as data |
| Agents and forge | Confirmation is decided by each tool, inherited by delegation and by created tools; the forge produces validated descriptions, never executable code |
| Generated code | Analyzed, then run only in an isolated sandbox (no network by default, read-only filesystem, no capabilities, resource limits; gVisor or Firecracker when available) |
| Network | Host firewall (admin port 8080 open to private networks and VPNs only), services bound to `127.0.0.1`, signed Core tokens, signed and expiring media URLs, proprietary DNS filter and upload scanning |
| Software connectors | The model never writes executable code: Rust-validated JSON descriptions, folders authorised by the administrator, fixed executables, clean environment, time and output limits |
| Privacy | Local by default; cloud, online voices and music recognition are optional; cameras and webcams join the NVR and record on events, with per-camera privacy options, masks and encryption at rest; widgets with personal data close when the person leaves |
| Updates | Only commits with a green CI run, post-install verification, nightly self-test and automatic rollback |

## Hardening guidance for operators

- Ports are fully separated: 80 and 443 serve only the public display, the admin desktop lives **only** on 8080
  and is never reachable through a path of the public port. Port 8080 speaks HTTPS with a certificate generated
  and renewed automatically by the local Nuxiva authority; plain HTTP from the network is redirected to HTTPS.
  Block 8080 at the edge (router or perimeter firewall) and keep 80, 443 and 8080 on your **local network**; for
  remote access use a VPN. MCP clients connect to `https://<host>:8080/mcp` trusting `/nuxiva-ca.crt`.
- Use strong passwords for the system users in the `nuxiva-admin` group and for the shared folder user.
- Create **standard** MCP tokens by default. Give **full access** tokens only to clients you trust, name them,
  review the audit log (`/api/mcp/audit`) and revoke tokens you no longer use.
- Keep **automatic updates** and `NUXIVA_UPDATE_REQUIRE_CI=1` enabled, and leave the nightly self-test on.
- Give the software connectors only the folders they need, with `read` access where writing is not required.
- Use `NUXIVA_AGENT_ACCESS=standard` if the agent does not need the whole server.
- Mark an external MCP server as *trusted* only if you control it.
- You are responsible for how cameras, audio, faces and plates are used where you live: Nuxiva offers privacy options per camera, and you configure them.

If you find a secret (key, token, password) committed to the repository or pasted in an issue, report it
privately at once so that it can be rotated.

---

# Politica di sicurezza (italiano)

Nuxiva OS gira su un server di casa con accesso a microfoni, telecamere, file, domotica e shell, e può essere
guidato da assistenti esterni via MCP: la sicurezza è un requisito di progetto. Modello **zero-trust**: ogni
endpoint, strumento e input è autenticato e validato, e ciò che può cambiare il mondo reale è confermato **dal
codice**, non solo dal prompt (sintesi nel [README, §5](README_IT.md#5-modello-di-sicurezza)).

- **Versioni supportate**: 5.x (`main`); le installazioni si aggiornano da sole solo con CI verde.
- **Come segnalare**: in privato, mai con una issue pubblica. Con la segnalazione privata di GitHub
  (*Security → Report a vulnerability*, se attiva) oppure via e-mail a `security@nunziotech.com` (in alternativa
  `aprilenunzio88@gmail.com`), oggetto «Nuxiva security report». Indicare componente e versione, impatto, passi
  per riprodurre, configurazione e log senza segreti.
- **Tempi (obiettivi)**: conferma entro 3 giorni lavorativi, valutazione entro 7 giorni; correzione entro 7 giorni
  se critica, 14 se alta, 30 se media, alla prossima versione se bassa; avviso pubblico dopo la correzione.
- **Divulgazione coordinata**: fino a 90 giorni dalla segnalazione; chi segnala è citato se lo desidera; non c'è
  un programma di ricompense.
- **Porto sicuro**: nessuna azione legale verso chi ricerca in buona fede, su installazioni proprie o autorizzate,
  senza danneggiare il servizio né accedere a più dati del necessario.
- **Ambito**: supervisore, pannello, server e client MCP, strumenti e fucina, nodi, Core e sandbox, musica,
  lavagna e telecamere, installatore e aggiornamenti, gestione dei segreti. **Fuori ambito**: ingegneria sociale,
  accesso fisico, DoS volumetrico, dipendenze senza exploit dimostrato, comportamenti dovuti a protezioni abbassate di proposito dall'amministratore.
- **Connettori e telecamere**: i connettori ricevono solo descrizioni JSON validate e cartelle autorizzate; le telecamere registrano su evento con cifratura a riposo e opzioni di privacy per telecamera, e la responsabilità d'uso è di chi le configura.
- **Consigli a chi installa**: l'amministrazione vive solo sulla 8080 in HTTPS con certificato automatico e non è
  raggiungibile dalla 80 o dalla 443; blocca la 8080 sul perimetro e tieni 80, 443 e 8080 solo in rete locale (VPN per l'accesso esterno),
  password robuste, token MCP standard per default e accesso completo solo a client fidati con revoca e controllo
  del registro, aggiornamenti automatici e collaudo attivi, configura le opzioni di privacy delle telecamere.
