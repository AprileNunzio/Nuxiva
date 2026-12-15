[🇬🇧 English](../../en/tutorials/quickstart.md) · [🇮🇹 Italiano](../../it/tutorials/quickstart.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/tutorials/quickstart.md)

# Démarrage rapide en 5 minutes

## 1. En termes simples (pour tous)
Imaginez **Nuxiva** comme un corps vivant pour votre maison ou votre laboratoire :
- Votre **PC principal** est le **Cerveau** (il réfléchit, écoute et mémorise).
- Votre **Raspberry Pi, PC portable, smartphone, ESP32 ou robot** sont les **Mains, les Yeux et les Oreilles**.
- Dès qu'un appareil rejoint le Wi-Fi, Nuxiva le détecte automatiquement et vous demande si vous voulez l'intégrer au réseau de confiance.

## 2. Guide pratique (étape par étape)
### Étape A — Installer le Cerveau sur Linux (Ubuntu/Debian)
```bash
git clone https://github.com/AprileNunzio/Nuxiva.git
cd Nuxiva
./install.sh
```
Ouvrez `https://<ip-serveur>:8080` pour terminer la configuration administrateur et connecter **Ollama** local (ex. `gemma4`).

### Étape B — Ajouter un PC Windows, un Raspberry Pi ou un Robot
- **PC Windows** : lancez le satellite Windows — il remonte automatiquement CPU, RAM, GPU (NVIDIA/AMD/Intel), VRAM, température GPU et batterie.
- **Raspberry Pi / Linux Edge** : branchez une webcam USB ou une clé Zigbee/Bluetooth ; elle apparaît automatiquement dans **Panneau de contrôle → Réseau**.
- **Canal de mise à jour** : dans **Nuxiva Update**, choisissez `main` (stable) ou `beta` (aperçu robotique).

## 3. Spécification technique et scientifique
- **Plan de contrôle** : HTTPS obligatoire sur le port `8080` (TLS 1.2/1.3, CA locale, HSTS). Applications publiques sur `80`/`443`.
- **Enrôlement Zero-Trust** : clés publiques Ed25519 enregistrées dans `MeshStateLedger` (`installer_wizard/backend/mesh_provisioner.py`).
- **Télémétrie autonome** : battements signés toutes les 30 s incluant périphériques (`node_peripherals.py`), signes vitaux (`node_vitals.py`) et synchronisation ledger (`mesh_sync.py`).
