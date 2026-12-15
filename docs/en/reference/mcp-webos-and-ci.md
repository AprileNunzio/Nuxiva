**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/reference/mcp-webos-and-ci.md) · [🇫🇷 Français](../../fr/reference/mcp-webos-and-ci.md) · [🇪🇸 Español](../../es/reference/mcp-webos-and-ci.md)

# MCP Clients, WebOS, Software Connectors & CI

## 1. In Simple Words (For Everyone)
Nuxiva connects cleanly to your favorite developer tools (Claude Desktop, Cursor, VS Code), drives creative apps (Blender, Godot, Unity, FreeCAD, FFmpeg) safely via Rust validation, and updates itself through two clean channels: **`main`** (stable) and **`beta`** (preview).

## 2. Key Capabilities
- **MCP Server (`:8080`)**: Connect Claude Desktop, Cursor, VS Code, Continue, and Cline over HTTPS with Bearer token auth.
- **Software Connectors (`nuxiva-app-bridge`)**: Structured JSON actions validated in Rust (no shell injection, authorized folders only, strict timeout).
- **WebOS Console (`client_web/`)**: Autonomous app manifests with 4-language dictionaries and container-query (`cq-*`) responsive layouts; nodes show only apps matching their actual hardware.
- **CI Pipeline & Release Channels**: `main` (stable default) and `beta` (preview). CI enforces `line_limit.py` (≤ 500 lines/file), `fs_boundary.py`, `docs_symmetry.py`, `changelog_valid.py`, Rust `cargo fmt`/`clippy`, ESP32 firmware, and full Python/JS tests.

## 3. Technical & Scientific Specification
- Every non-merge commit adds a 4-language JSON release note under `changelog/YYYYMMDDhhmmss-slug.json`.
- Merge commits on branch creation are handled cleanly by `scripts/ci/changelog_required.py`.
