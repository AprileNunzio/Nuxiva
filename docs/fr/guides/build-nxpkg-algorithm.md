[🇬🇧 English](../../en/guides/build-nxpkg-algorithm.md) · [🇮🇹 Italiano](../../it/guides/build-nxpkg-algorithm.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/guides/build-nxpkg-algorithm.md)

# Créer et signer des paquets d'algorithmes `.nxpkg`

## 1. En termes simples (pour tous)
Les paquets `.nxpkg` sont comme des **briques LEGO sécurisées pour l'intelligence**. Si une brique échoue, Nuxiva bascule instantanément sur le cœur natif Rust sans interrompre le robot.

## 2. Guide pratique
1. Déclarez un slot anatomique (ex. `senses.vision.gesture`) et des permissions minimales dans `manifest.json`.
2. Validez les tests de contrat, signez avec votre clé Ed25519 et installez depuis le port `8080` avec **Auto-Fit** matériel.

## 3. Spécification technique et scientifique
- **Sandbox** : blocage statique et dynamique des imports interdits (`subprocess`, accès disque direct).
- **Fallback garanti** : repli automatique vers le noyau Rust (`nuxiva_gesture_core`).
