[🇬🇧 English](../../en/adr/0002-zero-trust-mesh-ledger.md) · [🇮🇹 Italiano](../../it/adr/0002-zero-trust-mesh-ledger.md) · [🇫🇷 Français](../../fr/adr/0002-zero-trust-mesh-ledger.md) · **[🇪🇸 Español]**

# ADR-0002: Ledger Mesh Zero-Trust con Cadena de Hash Ed25519

- **Estado**: Aceptado · **Fecha**: 2026-12-15

## 1. En palabras simples
Cada dispositivo firma sus mensajes (Ed25519) y cada acción queda en una cadena SHA-256 verificable.

## 2. Decisión
`MeshStateLedger` + sobres firmados (`mesh_sync.py`) garantizan revocación instantánea y auditoría inmutable.
