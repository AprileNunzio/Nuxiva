**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/adr/0002-zero-trust-mesh-ledger.md) · [🇫🇷 Français](../../fr/adr/0002-zero-trust-mesh-ledger.md) · [🇪🇸 Español](../../es/adr/0002-zero-trust-mesh-ledger.md)

# ADR-0002: Zero-Trust Ed25519 Hash-Chained Mesh Ledger

- **Status**: Accepted · **Date**: 2026-12-15

## 1. In Simple Words (For Everyone)
Every device in Nuxiva signs its messages like a wax seal, and every change is written in an unbreakable chain of pages so no intruder can fake a robot command.

## 2. Decision & Consequences
- **Context**: Distributed home/industrial robots across Wi-Fi and Ethernet cannot rely on implicit LAN trust.
- **Decision**: Every node enrolls with an Ed25519 keypair, signs P2P heartbeats (`mesh_sync.py`), and records state transitions (enrollment, revocation, calibrations, taught scenes, robot tasks) in a SHA-256 hash-chained `MeshStateLedger`.
- **Consequences**: Instant node revocation, tamper-evident audit trail, and offline resilience.
