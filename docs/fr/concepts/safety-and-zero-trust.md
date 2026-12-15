[🇬🇧 English](../../en/concepts/safety-and-zero-trust.md) · [🇮🇹 Italiano](../../it/concepts/safety-and-zero-trust.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/concepts/safety-and-zero-trust.md)

# Sécurité Déterministe et Architecture Zero-Trust

## 1. En termes simples (pour tous)
Dans Nuxiva, **l'IA ne commande jamais les moteurs directement**. Chaque mouvement passe par un **SafetyGuard** matériel/URDF, un **E-Stop persistant** et des réflexes de survie (batterie/température).

## 2. Quatre barrières de sécurité
1. **SafetyGuard URDF** (`embodiment_safety.py`) : limites position, vitesse, couple.
2. **E-Stop persistant** sur disque.
3. **Réflexes vitaux** (`node_vitals.py`) : blocage automatique ≤ 15 % batterie ou ≥ 80 °C.
4. **Mesh Zero-Trust Ed25519 & DNS Shield** (CERT Polska).

## 3. Spécification technique et scientifique
- Invariant vérifié avant chaque trame et journalisé dans la chaîne SHA-256 `MeshStateLedger`.
