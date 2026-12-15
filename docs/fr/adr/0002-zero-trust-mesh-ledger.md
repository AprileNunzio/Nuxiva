[🇬🇧 English](../../en/adr/0002-zero-trust-mesh-ledger.md) · [🇮🇹 Italiano](../../it/adr/0002-zero-trust-mesh-ledger.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/adr/0002-zero-trust-mesh-ledger.md)

# ADR-0002 : Ledger Mesh Zero-Trust chaîné par Ed25519

- **Statut** : Accepté · **Date** : 2026-12-15

## 1. En termes simples
Chaque appareil signe ses messages (Ed25519) et chaque action est inscrite dans une chaîne SHA-256 vérifiable.

## 2. Décision
`MeshStateLedger` + enveloppes signées (`mesh_sync.py`) garantissent révocation instantanée et audit infalsifiable.
