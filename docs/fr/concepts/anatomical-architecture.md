[🇬🇧 English](../../en/concepts/anatomical-architecture.md) · [🇮🇹 Italiano](../../it/concepts/anatomical-architecture.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/concepts/anatomical-architecture.md)

# Architecture Anatomique de l'OS

## 1. En termes simples (pour tous)
**Nuxiva est organisé comme un être vivant** : **Sens** (yeux, oreilles, batterie/température), **Esprit** (Cerveau Gemma 4, mémoire), **Réflexes** (sécurité instantanée E-Stop), **Action** (bras robotiques, voix), **Corps** (URDF), **Habitat** (maison/mesh) et **Système Immunitaire** (Zero-Trust, Ed25519, DNS Shield).

## 2. Architecture visuelle
```mermaid
flowchart TB
  Senses["Sens"] --> Reflexes["Réflexes (Sécurité Rust / E-Stop)"]
  Senses --> Mind["Esprit (Cerveau LLM)"]
  Mind --> Action["Action (IK + HAL Robot)"]
  Reflexes --> Action
```

## 3. Spécification technique et scientifique
- Contrats d'entrée/sortie validés par `test_anatomy_platform.py` et modules `.nxpkg` remplaçables à chaud.
- Exécution locale déterministe des réflexes sur le nœud edge même hors ligne.
