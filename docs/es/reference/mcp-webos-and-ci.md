[🇬🇧 English](../../en/reference/mcp-webos-and-ci.md) · [🇮🇹 Italiano](../../it/reference/mcp-webos-and-ci.md) · [🇫🇷 Français](../../fr/reference/mcp-webos-and-ci.md) · **[🇪🇸 Español]**

# Clientes MCP, WebOS, Conectores de Software y CI

## 1. En palabras simples (para todos)
Nuxiva se conecta a Claude Desktop, Cursor y VS Code por MCP, controla Blender/Godot/FreeCAD/FFmpeg validado en Rust sin shell, y usa dos canales: **`main`** (estable) y **`beta`** (vista previa).

## 2. Capacidades clave
- **MCP (`:8080`)** · **Conectores Rust (`nuxiva-app-bridge`)** · **WebOS (`client_web/`)** · **CI completa** (`line_limit.py`, `fs_boundary.py`, `docs_symmetry.py`, Rust, ESP32, tests Python/JS).

## 3. Especificación técnica y científica
- Cada commit añade una nota en 4 idiomas en `changelog/` validada por `changelog_valid.py`.
