[🇬🇧 English](../../en/reference/mcp-webos-and-ci.md) · **[🇮🇹 Italiano]** · [🇫🇷 Français](../../fr/reference/mcp-webos-and-ci.md) · [🇪🇸 Español](../../es/reference/mcp-webos-and-ci.md)

# Client MCP, WebOS, Connettori Software e CI

## 1. Spiegato semplice (per tutti)
Nuxiva si collega ai tuoi strumenti di sviluppo (Claude Desktop, Cursor, VS Code), pilota software creativi (Blender, Godot, Unity, FreeCAD, FFmpeg) validati in Rust senza mai eseguire shell arbitrarie, e si aggiorna su due canali puliti: **`main`** (stabile) e **`beta`** (anteprima).

## 2. Funzionalità principali
- **Server MCP (`:8080`)**: pronto per Claude Desktop, Cursor, VS Code, Continue e Cline su HTTPS.
- **Connettori Software (`nuxiva-app-bridge`)**: descrizioni JSON validate in Rust (nessuna shell, solo cartelle autorizzate, timeout rigido).
- **Console WebOS (`client_web/`)**: app autonome in 4 lingue con layout container-query (`cq-*`); ogni nodo mostra solo le app compatibili col proprio hardware reale.
- **Pipeline CI & Canali**: `main` (stabile predefinito) e `beta` (anteprima). La CI verifica `line_limit.py` (≤ 500 righe), `fs_boundary.py`, `docs_symmetry.py`, `changelog_valid.py`, Rust `cargo fmt`/`clippy`, firmware ESP32 e test Python/JS.

## 3. Specifica tecnica e scientifica
- Ogni commit non di merge aggiunge una nota di rilascio 4-lingue in `changelog/AAAAMMGGhhmmss-slug.json`.
- I commit di merge sono gestiti correttamente da `scripts/ci/changelog_required.py`.
