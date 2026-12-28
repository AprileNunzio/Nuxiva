**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/adr/0003-extension-points-and-provider-chains.md) · [🇫🇷 Français](../../fr/adr/0003-extension-points-and-provider-chains.md) · [🇪🇸 Español](../../es/adr/0003-extension-points-and-provider-chains.md)

# ADR-0003: Extension Points, Provider Chains and External Repositories

- **Status**: Accepted, steps 1-4 implemented · **Date**: 2026-12-16

## 1. In Simple Words (For Everyone)
Every part of Nuxiva that can be done in more than one way (a widget, a data source, a tool, an agent, a reasoning method, an algorithm such as number-plate recognition) becomes a **slot**. Each slot holds an ordered list of **providers**: the default first, then as many fallbacks as you want. You manage the lists from the admin page on port `8080`. Anyone can publish their own providers in an external repository, and you can install them at your own risk. Nuxiva works fully on its own without any repository.

## 2. Decision
- **One concept**: the extension point (slot) with a typed input/output contract. The existing anatomical slots become the first kind of slot.
- **One package format**: a folder with a manifest (`manifest.toml`), distributable as a signed `.nxpkg` archive or installed from a GitHub release identified by a tag **and** a verified commit hash.
- **Provider chains**: each slot stores an ordered chain (default, fallback 1..N). The dispatcher walks the chain on error, timeout or rejected output and records per-provider statistics. Today it only falls back to a single default.
- **External repositories**: a repository publishes a signed index (packages, versions, hashes, signers). Nuxiva fetches, verifies and caches it. The user installs, configures and orders providers from `8080`.
- **Configuration from `8080`**: per slot provider selection, parameters, extra API endpoints and provider changes. API keys are stored only in the encrypted vault.

## 3. Current State in the Code
- Anatomical slots with an active and a default algorithm: `installer_wizard/backend/anatomy_scanner.py`, selection, profiles, Auto-Fit and conformance tests in `anatomy_api.py`.
- Single-level fallback with timeout: `anatomy_dispatcher.py`.
- `.nxpkg` verification (checksums, Ed25519 signature, signer fingerprint, declared permissions, safe archive paths, atomic install): `nxpkg.py`.
- Store repositories (URL, enabled flag, cached package list): `agenti/infrastruttura/store/repositories.py`.
- Widgets, agents and skills have their own discovery (for example `widget/<id>/widget.json`) outside the slot model.

## 4. Gaps
1. Only anatomical algorithms are replaceable. Widgets, sources, tools, agents and reasoning have no slot or fallback chain.
2. Fallback is a single level.
3. Repositories are not a verified remote index: no signed index, versioning or update flow.
4. No user-facing trust decision for authors, and no distinction between official, trusted and untrusted packages in the install flow.
5. Network permissions cover algorithms only; widgets and sources do not declare hosts.
6. No single place for provider configuration and credentials.

## 5. Security Model
**Principles**: deny by default, least privilege, every external artefact verified before use, every change audited in the mesh ledger, and the immutable laws and safety controls are never overridable by a package or by the user.

### 5.1 Trust levels
| Level | Meaning | Install flow |
| :--- | :--- | :--- |
| Official | Signed with the Nuxiva key shipped with the system | Normal |
| Trusted author | Signed by a key the admin explicitly trusted (fingerprint shown) | Permission review |
| Untrusted | Unsigned or unknown signer | Explicit risk warning, typed confirmation, disabled by default |

### 5.2 Threats and countermeasures
| Threat | Countermeasure | Covered today |
| :--- | :--- | :--- |
| Malicious or tampered package (supply chain) | Mandatory SHA-256 checksums, Ed25519 signature checked against a trusted-signer list, pinned commit hash for GitHub installs, no auto-update without review | Checksums, signature and path safety yes; trusted-signer list not applied by the install endpoint |
| Malicious repository | Signed index, per-repository enable switch, size and count limits, no execution at index fetch time | Partial |
| SSRF and uncontrolled egress | Resolve and validate the destination IP after DNS, refuse loopback, private, link-local and metadata ranges, no redirects to other hosts, per-provider host allow-list through the Rust egress proxy | Only two metadata hosts blocked |
| Privilege escalation from `8080` | Admin role check plus fine-grained permission for install and provider changes, re-authentication for risky actions, ledger entry per change | Admin check, CSRF header and ledger yes; no re-authentication |
| Weak authentication and CSRF | Session cookie `HttpOnly`, `SameSite`, `Secure`; custom request header on every state change; Origin check; rate limiting and lockout | Cookie flags and custom header yes; Origin check only on setup routes |
| Secret and API key leakage | Vault encryption, never logged, never returned to the browser, never passed to untrusted providers except the one that owns it | Vault exists; provider key handling to be defined |
| Rollback and downgrade | Version must increase unless the admin confirms, keep the previous version for one-click rollback, signed index carries a minimum version | No version check; backup deleted right after install |
| Denial of service | Compressed and decompressed size limits, file count limit, per-provider timeout, CPU and memory limits, concurrency cap, circuit breaker after repeated failures | Compressed size limit and timeout; no decompressed limit, timed-out threads keep running |
| Code execution inside the server | Third-party code runs in a separate sandboxed process (gVisor/Firecracker), never in the supervisor process | Static AST audit only, code runs in process |
| Physical actuators | Packages cannot drive actuators in senses, mind and immune domains; actuator providers need a separate explicit approval | Domain rule exists |

### 5.3 Weaknesses already present in the code (list only, nothing changed)
1. `POST /api/anatomy/algorithms/install` calls `install_nxpkg` without a trusted-signer list and without requiring a signature, so unsigned packages install, and a package signed by any key embedded in the archive is reported as trusted.
2. Third-party Python is executed in the supervisor process (`exec_module`) after a static AST check only. The check is bypassable (for example attribute access on builtins or `importlib`), and module-level code runs before the timeout applies.
3. A timed-out algorithm keeps running in its worker thread, so repeated calls can exhaust the four workers.
4. Repository URL validation accepts `http` and `file` and blocks only two metadata hosts. Loopback, private ranges, DNS rebinding and redirects are not handled, and the package list is accepted from the client request body.
5. Package extraction checks the compressed upload size but not the decompressed size or the file count (zip bomb).
6. Reinstalling a package overwrites the previous version with no version comparison, and the backup is removed immediately.
7. Origin checking is applied on setup routes but not in `require_admin`, which relies on `SameSite=Lax` and the custom header alone.
8. Package installs write to the ledger, but no re-authentication is requested before installing code.

## 6. Implementation Order
1. Approve this manifest and slot contract (this document).
2. Multi-level provider chains in the dispatcher and in the saved user state.
3. `8080` Providers page: default and fallback order for the existing slots, ANPR included.
4. Signed repository index, versions, signer trust screen, GitHub release install with commit hash.
5. Per-provider network permissions through the egress proxy (unblocks the pollen and transit widgets of issue #76).
6. Sandboxed process execution for third-party code and the fixes for section 5.3.
7. Migrate widgets, sources, tools, agents and reasoning under slots, one area at a time.
