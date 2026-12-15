[🇬🇧 English](../../en/reference/mcp-webos-and-ci.md) · [🇮🇹 Italiano](../../it/reference/mcp-webos-and-ci.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/reference/mcp-webos-and-ci.md)

# Clients MCP, WebOS, Connecteurs Logiciels et CI

## 1. En termes simples (pour tous)
Nuxiva s'intègre à Claude Desktop, Cursor et VS Code via MCP, pilote Blender/Godot/FreeCAD/FFmpeg via Rust sans shell, et propose deux canaux : **`main`** (stable) et **`beta`** (aperçu).

## 2. Points clés
- **MCP (`:8080`)** · **Ponts logiciels Rust (`nuxiva-app-bridge`)** · **WebOS (`client_web/`)** · **CI complète** (`line_limit.py`, `fs_boundary.py`, `docs_symmetry.py`, Rust, ESP32, tests Python/JS).

## 3. Spécification technique et scientifique
- Chaque commit ajoute une note 4 langues dans `changelog/` validée par `changelog_valid.py`.
