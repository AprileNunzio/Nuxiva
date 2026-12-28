# Nuxiva Solar

Workbench agentico per Windows, installabile accanto alla chat volante. Architettura: [ADR-0004](../docs/it/adr/0004-nuxiva-solar-windows.md).

Fasi completate: 1 fondazione (`solar-domain`, `solar-system`, `solar-vault`, `solar-projects`, `solar-chat`), 2 guardiano (`solar-guard`), 3 API locale e MCP (`solar-api`, `solar-mcp`).

```
cd solar
cargo test --workspace --all-features
```

## Verifica locale

```
pwsh scripts/check.ps1
```

Esegue formattazione, clippy e test dell'intero workspace.

Avvio dell'app: `cargo run -p nuxiva-solar-shell --release`.
