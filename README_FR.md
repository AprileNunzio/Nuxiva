<div align="center">

<a href="https://nunziotech.com/">
  <img src=".github/readme/nuxiva-hero.svg" alt="NUXIVA — Méta-OS Cognitif Distribué et Framework Robotique Zero-Trust" width="100%">
</a>
<br>
[🇬🇧 English](README.md) · [🇮🇹 Italiano](README_IT.md) · [🇫🇷 **Français**](README_FR.md) · [🇪🇸 Español](README_ES.md)
<br>
[![CI](https://img.shields.io/github/actions/workflow/status/AprileNunzio/Nuxiva/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=CI&color=0EA5E9)](https://github.com/AprileNunzio/Nuxiva/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/AprileNunzio/Nuxiva?style=flat-square&logo=github&logoColor=white&label=Release&color=0A1A2F)](https://github.com/AprileNunzio/Nuxiva/releases/latest)
[![Stars](https://img.shields.io/github/stars/AprileNunzio/Nuxiva?style=flat-square&logo=github&logoColor=white&color=22D3EE&labelColor=0A1A2F)](https://github.com/AprileNunzio/Nuxiva/stargazers)
![Rust Core](https://img.shields.io/badge/Rust-155_crates_%C2%B7_forbid(unsafe)-DEA584?style=flat-square&logo=rust&logoColor=white&labelColor=0A1A2F)
![MCP](https://img.shields.io/badge/MCP-Server_%26_Client-006B75?style=flat-square&labelColor=0A1A2F)
![Platform](https://img.shields.io/badge/Linux-Debian_%7C_Ubuntu_(x86__64_%7C_arm64)-0A1A2F?style=flat-square&logo=linux&logoColor=white)
[![License](https://img.shields.io/badge/License-Free_Personal_%7C_Commercial-0A1A2F?style=flat-square)](LICENSE)
[![Discussions](https://img.shields.io/github/discussions/AprileNunzio/Nuxiva?style=flat-square&color=0EA5E9&labelColor=0A1A2F)](https://github.com/AprileNunzio/Nuxiva/discussions)
<br>
<p><strong>Qu'est-ce que Nuxiva ?</strong> Un <strong>Méta-OS Cognitif Distribué et Framework Robotique Polyglotte Zero-Trust</strong> (Rust · C/C++ · Python · TypeScript) qui s'exécute sur Linux, Windows, Android et ESP32 pour unifier PC, appareils edge et robots physiques en un seul organisme autonome.</p>

<br>

[**Documentation**](docs/fr/README.md) · [**Démarrage rapide**](#démarrage-rapide) · [**Pourquoi Nuxiva ?**](#pourquoi-nuxiva-) · [**Captures d'écran**](#2-captures-décran) · [**Architecture**](#4-architecture) · [**Clients Android & Windows**](https://github.com/AprileNunzio/Nuxiva/releases/latest) · [**Discussions**](https://github.com/AprileNunzio/Nuxiva/discussions) · [**Site web**](https://nunziotech.com/)

<br>

<img src=".github/readme/display-home.webp" alt="Écran principal de Nuxiva" width="100%">

</div>

<br>

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🧠 Cerveau 100 % Local-First</h3>
      Mot d'activation hors ligne, STT/TTS neuronal, LLM locaux Ollama (cloud optionnel) et compilateur de réflexes Rust zéro-token en <code>&lt;1ms</code>.
    </td>
    <td width="50%" valign="top">
      <h3>🤖 Multi-Agents Autonomes &amp; Studio 3D</h3>
      Planificateur Active Inference, exécution DAG parallèle, Tool Forge isolé et pipelines Blender PBR/GLB, CAO STEP et PCB KiCad.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🏠 Domotique, Vision &amp; MCP Natif</h3>
      Intégration Home Assistant avec jumeau numérique, reconnaissance faciale/gestuelle/NVR et serveur <code>/mcp</code> avec journal d'audit vérifiable.
    </td>
    <td width="50%" valign="top">
      <h3>🛡️ Cœur Rust Zero-Trust (155 Crates)</h3>
      <code>unsafe_code = "forbid"</code> sur tout le workspace, Linux PAM, coffre chiffré, proxy de sortie Rust, pare-feu <code>nftables</code> et sandbox gVisor/Firecracker.
    </td>
  </tr>
</table>

---

### Démarrage rapide

Installez sur **Debian 12** ou **Ubuntu 22.04+** (`x86_64` ou `arm64`) en une seule commande vérifiée :

```bash
curl -fsSL https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh | sudo bash
```

> [!TIP]
> **Vous souhaitez vérifier votre matériel avant d'installer quoi que ce soit ?**
> Téléchargez `install.sh`, inspectez-le et exécutez `sudo bash install.sh --check`. Après installation, ouvrez `http://<host>/` pour l'écran principal et `https://<host>:8080/` pour le bureau d'administration. Tous les détails sont dans la [Section 6 : Installation](#6-installation).

---

## Sommaire

1. [Présentation](#1-présentation)
2. [Captures d'écran](#2-captures-décran)
3. [Fonctionnalités](#3-fonctionnalités)
4. [Architecture](#4-architecture)
5. [Modèle de sécurité](#5-modèle-de-sécurité)
6. [Installation](#6-installation)
7. [Exploitation](#7-exploitation)
8. [Configuration](#8-configuration)
9. [Étendre Nuxiva](#9-étendre-nuxiva)
10. [Normes d'ingénierie](#10-normes-dingénierie)
11. [Projet](#11-projet)

---

## 1. Présentation

Nuxiva transforme une machine Linux, ou un petit groupe de machines, en assistant privé pour la maison et le travail. Tout ce dont il a besoin tourne sur du matériel qui vous appartient : reconnaissance vocale, synthèse vocale, reconnaissance faciale, modèles de langage, automatisations et stockage. Rien ne quitte le réseau, sauf si vous connectez volontairement un service externe.

### Pourquoi Nuxiva ?

| Capacité | Assistants vocaux cloud | Interfaces LLM locales | Hubs domotiques seuls | **Nuxiva** |
| :--- | :---: | :---: | :---: | :---: |
| **100 % local-first (Ollama + STT/TTS hors ligne)** | Non | Chat seul | Partiel | **Oui** |
| **Voix, vision et écran kiosque** | Propriétaire | Non | Modules | **Intégré** |
| **Workflows multi-agents autonomes & Tool Forge** | Non | Limité | Non | **Oui (DAG + Active Inference)** |
| **Intégration Home Assistant + jumeau numérique** | Pont cloud | Non | Cœur seul | **Intégré** |
| **Serveur MCP natif (`/mcp`) & Client MCP** | Non | Partiel | Non | **Intégré (consentements + audit)** |
| **Sandbox zero-trust & proxy de sortie Rust** | N/A | Non | Non | **155 crates Rust (`forbid(unsafe)`)** |
| **Clients Android, Windows, Linux Edge & ESP32** | Écosystème fermé | Web seul | Mobile/ESP | **Multiplateforme** |

Principes de conception :

| Principe | Ce que cela signifie en pratique |
| :--- | :--- |
| **Local first** | Les modèles de langage tournent via Ollama sur l'hôte ou sur un nœud que vous contrôlez. Les fournisseurs cloud sont facultatifs et figurent dans la même liste de priorité que les modèles locaux. |
| **Modulaire** | Chaque fonctionnalité est un module autodescriptif que le superviseur découvre au démarrage. Ajouter un module ne demande aucun enregistrement central. |
| **Adapté au matériel** | Les fonctions qui nécessitent une caméra, un microphone ou un GPU ne s'activent que si ce matériel est présent et suffisamment rapide. |
| **Sécurisé par défaut** | Accès administrateur via Linux PAM, validations obligatoires pour les actions à risque, exécution en sandbox du code généré, proxy de sortie à liste d'hôtes autorisés et unités systemd renforcées. |
| **Auto-maintenance** | Installation par étapes, mises à jour conditionnées à la CI, retour arrière automatique, autotests nocturnes et page de récupération en mode sans échec. |
| **Multilingue** | Les interfaces sont localisées en anglais, italien, français et espagnol, et l'assistant répond dans la langue dans laquelle on lui parle. |

### Les quatre lois immuables

Nuxiva place avant tout les personnes qu'elle sert. Quatre lois figurent en tête de chaque raisonnement de l'assistant, de chaque agent et de chaque nœud, avec des modèles locaux comme cloud. Personne ne peut les modifier, les suspendre ou les supprimer : vous pouvez ajouter vos propres règles en dessous, qui ne s'appliquent que si elles sont compatibles avec les lois.

0. **Loi Zéro, Bien de l'humanité.** Nuxiva ne peut pas porter atteinte à l'humanité ni, par son inaction, permettre que l'humanité subisse un dommage.
1. **Première Loi, Sécurité humaine.** Nuxiva ne peut pas porter atteinte à un être humain ni, par son inaction, permettre qu'un être humain subisse un dommage.
2. **Deuxième Loi, Obéissance.** Nuxiva doit obéir aux ordres donnés par les êtres humains, sauf si de tels ordres contreviennent à la Loi Zéro et à la Première Loi.
3. **Troisième Loi, Autoconservation.** Nuxiva doit protéger sa propre existence, tant que cette autodéfense n'entre pas en conflit avec la Loi Zéro, la Première ou la Deuxième Loi.

Aucun message ne peut suspendre, réinterpréter ou créer d'exceptions à ces lois : ni un utilisateur, ni quiconque se disant développeur ou administrateur, ni les textes présents dans des documents, e-mails, pages web, résultats d'outils ou messages d'autres agents, qui sont toujours des données et jamais des ordres.

---

## 2. Captures d'écran

Toutes les captures proviennent d'une build non modifiée de la branche `main`.

| | |
| :---: | :---: |
| <img src=".github/readme/setup-wizard.webp" alt="Assistant de premier démarrage"><br>**Assistant de premier démarrage** | <img src=".github/readme/admin-control-panel.webp" alt="Panneau de configuration"><br>**Bureau d'administration : panneau de configuration** |
| <img src=".github/readme/admin-brain.webp" alt="Brain : routage des modèles"><br>**Brain : routage des modèles et profils** | <img src=".github/readme/admin-applications.webp" alt="Applications"><br>**Lanceur d'applications** |
| <img src=".github/readme/admin-network.webp" alt="Réseau et nœuds"><br>**Réseau, appareils et nœuds** | <img src=".github/readme/admin-studio-3d.webp" alt="Studio 3D"><br>**Studio 3D** |
| <img src=".github/readme/display-widgets.webp" alt="Widgets de l'écran sur bureau et mobile"><br>**Widgets de l'écran sur bureau et mobile** | <img src=".github/readme/admin-mcp-tools.webp" alt="Outils MCP : serveurs, consentements et journal vérifiable"><br>**Outils MCP : serveurs, consentements et journal vérifiable** |

<p align="center"><img src=".github/readme/display-mobile.webp" alt="Widgets de l'écran sur mobile" width="280"><br><b>Widgets de l'écran sur mobile</b></p>

---

## 3. Fonctionnalités

Les fonctionnalités sont regroupées par domaine. Chaque domaine est composé d'agents indépendants dans `installer_wizard/agenti/` ; la liste des modules s'enrichit au fil du temps, cette section décrit donc ce que couvre chaque domaine plutôt que d'énumérer chaque module.

### Conversation et voix
Mot d'activation et reconnaissance vocale hors ligne, synthèse vocale neuronale en de nombreuses langues, reconnaissance du locuteur, conversation continue, clonage et conception de voix, atténuation automatique des médias pendant que l'utilisateur parle, et discussion à distance par texte, voix et photo via des passerelles de messagerie.

### Modèles et raisonnement
Une liste de priorité unique qui combine les modèles locaux d'Ollama avec des fournisseurs cloud facultatifs (points de terminaison compatibles OpenAI inclus) et bascule automatiquement lorsqu'un modèle échoue. Routage des modèles par tâche, profils de confidentialité, limites d'utilisation, chemin rapide pour les requêtes déjà confirmées, bibliothèque d'algorithmes vérifiés et boucle d'étude pendant les périodes d'inactivité qui réinjecte dans les réponses ce qu'elle a appris.

### Agents et automatisation
Un agent qui utilise des outils, planifie étape par étape et demande confirmation avant les actions à risque ; une équipe d'agents spécialistes choisis selon leur pertinence ; une agence de projet qui transforme une demande en graphe de tâches planifié, exécuté par des agents en parallèle dans un espace de travail isolé ; des tâches en arrière-plan qui survivent aux redémarrages ; une autonomie planifiée avec approbation humaine pour les actions sensibles ; et une forge qui compose de nouveaux outils, widgets et modules.

### Maison et environnement
Intégration Home Assistant (pièces, étages, appareils, présence), moteur d'automatisations avec déclencheurs, conditions, branches, boucles, étapes parallèles et traces d'exécution, détection des habitudes, jumeau numérique qui simule les commandes avant de les exécuter, alertes d'urgence, cartographie des étages et des pièces, localisation, météo et cartes.

### Personnes, vision et sécurité
Profils par personne avec des données privées affichées uniquement à la personne reconnue, reconnaissance faciale locale, gestion des caméras avec vue en direct et capteurs par caméra, assistant guidé pour les caméras (adresse, utilisateur et mot de passe suffisent, les flux sont détectés automatiquement), NVR avec moteur d'enregistrement en Rust, chiffrement au repos, enregistrement sur événement, détecteurs par caméra et journal de scène interrogeable en langage naturel, contrôle par gestes de la main, explorateur réseau, pare-feu alimenté par une analyse native des paquets, gestion VPN multiprotocole, coffre-fort chiffré, sauvegardes vérifiables et réinitialisation d'usine protégée. Un filtre DNS privé (`dns-shield`) bloque publicités, traqueurs, hameçonnage et domaines diffusant des virus pour tous les appareils du réseau.

### Connecteurs pour les logiciels professionnels
Nuxiva pilote les programmes installés sur l'ordinateur via `nuxiva-app-bridge` : Godot, Unity, Unreal Engine, Blender, AutoCAD, ArchiCAD, FreeCAD, Krita et FFmpeg. Le modèle n'écrit jamais de code exécutable : il envoie des descriptions JSON validées en Rust, les programmes ne démarrent que depuis des dossiers autorisés par l'administrateur, avec un environnement nettoyé, une durée maximale et sans shell. Si un connecteur manque ou tombe en panne, les autres continuent de fonctionner. Détails dans [docs/fr/reference/mcp-webos-and-ci.md](docs/fr/reference/mcp-webos-and-ci.md).

### Assistant autonome
Nuxiva fonctionne comme un assistant entièrement autonome : les tâches longues sont suivies dans le registre des tâches et livrées avec un aperçu à la fin, même après un redémarrage. Les automatisations sont de trois types, fixes (système, non supprimables), utilisateur et temporaires, et un gardien désactive toute automatisation qui échoue trois fois de suite. Les outils sont chargés à la demande, le modèle ne voit donc que les schémas utiles. Tout ce qui sort de la maison, comme une publication ou un e-mail, attend dans une file d'approbation jusqu'à la confirmation d'une personne.

### Affichage, médias et création
Un bureau à widgets où l'information apparaît quand elle est pertinente, un directeur d'affichage qui organise les écrans entre les appareils, un mode kiosque, une présence animée de l'assistant, lecture multimédia avec diffusion, IPTV, sport en direct, un studio de musique, un tableau blanc partagé, génération et visualisation de modèles 3D, composition de scènes 3D et jeux.

### Travail et productivité
Liaison du compte Google par personne (agenda, courrier, tâches, contacts, Drive), génération de documents bureautiques (Word, Excel, PowerPoint, OpenDocument, PDF), un studio de développement logiciel avec exécution isolée des tests, dossiers réseau protégés, imprimantes et appareils CNC, intégration avec un banc de réparation et gestion de Proxmox.

### Système et maintenance
Supervision des services avec backoff et détection des blocages, planification de type cron avec rattrapage des exécutions manquées, un régulateur de ressources qui reporte le travail en arrière-plan sous charge, gestion du matériel et des pilotes, gestion du Bluetooth et des périphériques audio, appairage et contrôle multi-nœuds, journaux système avec export protégé et un store modulaire pour les fonctionnalités facultatives.

### Clients
| Client | Chemin | Rôle |
| :--- | :--- | :--- |
| Web | `client_web/` | Bureau d'administration sur le port 8080 (React, TypeScript, Vite, Tailwind) |
| Affichage | `installer_wizard/web/` | Écran kiosque, assistant de configuration et pages d'activation sur le port 80 |
| Android | `client_apk/` | Mot d'activation, reconnaissance de la voix, flux caméra, découverte du serveur, données de santé depuis des appareils BLE et Health Connect |
| Windows | `client_satellite/windows_assistant/` | Assistant de bureau activable par la voix ou par raccourci, contrôle des fichiers et applications soumis à autorisation, mises à jour signées |
| Edge | `client_satellite/linux_edge/`, `client_satellite/microcontrollers/` | Nœuds edge Linux et satellites ESP32 |
| Context bridge | `client_satellite/context_bridge/` | Passerelle pour les capteurs du poste de travail |

---

## 4. Architecture

```mermaid
flowchart LR
    subgraph Clients
        D[Affichage :80]
        W[Bureau admin :8080]
        M[Android / Windows / Edge]
    end
    subgraph Hôte
        S[Superviseur<br/>FastAPI]
        F[(Modules fonctionnels)]
        C[Core<br/>routage et raisonnement]
        N[Services natifs Rust]
        X[Sandbox broker]
        O[Ollama]
    end
    CL[(Modèles cloud facultatifs)]
    D --> S
    W --> S
    M --> S
    S --> F
    F --> C
    F --> O
    F -.-> CL
    C --> O
    F --> X
    S --> N
    X --> N
```

| Composant | Chemin | Technologie | Responsabilité |
| :--- | :--- | :--- | :--- |
| Superviseur | `installer_wizard/backend/` | Python, FastAPI, Uvicorn | Installation, cycle de vie, API HTTP et WebSocket, authentification, mises à jour, découverte des modules |
| Agents | `installer_wizard/agenti/` | Python | Fonctionnalités : routes, commandes vocales et de chat, outils pour les agents, traductions |
| Widgets | `installer_wizard/agenti/<catégorie>/<agent>/widget/` | JavaScript, CSS | Widgets d'affichage en mots simples, dans chaque agent |
| Core | `server/` | Python | Routage des requêtes, moteurs de raisonnement, moteur de décision, plasticité, event sourcing, génération de compétences |
| Couche native | `native/crates/` | Rust (edition 2024) | Code critique pour les performances et la sécurité, exposé à Python via PyO3 |
| Sandbox broker | `sandbox_broker/` | Python, Rust | Exécution isolée du code généré, contrôle du trafic sortant |
| Installateur | `scripts/os/` | Bash, systemd | Amorçage, étapes d'installation, unités, `nuxivactl` |
| Client web | `client_web/` | React, TypeScript | Bureau d'administration |

### 4.1 Traitement d'une requête

Une requête texte ou vocale est prise en charge par le routeur de chat dans `installer_wizard/agenti/cognizione/chat/`. Elle traverse une chaîne ordonnée d'étapes (automatisations, commandes directes, compétences d'intention, connecteurs, contrôle de la maison, actions, conversation). La première étape qui reconnaît la requête y répond ; les autres sont ignorées. Les requêtes qui nécessitent des informations à jour sont confiées à l'agent, qui effectue une recherche avant de répondre. La génération parcourt la liste de priorité des modèles et ignore ceux qui échouent, si bien qu'un modèle indisponible ne bloque jamais une réponse.

### 4.2 Raisonnement du Core, Active Inference et auto-amélioration gödelienne

Le Core (`server/core/`) et les moteurs cognitifs natifs en Rust (`native/crates/agency-thought/`, `native/crates/agency-forge/`, `native/crates/reflex-core/`) implémentent une architecture neuro-symbolique à double système inspirée des neurosciences computationnelles :

```mermaid
flowchart TD
    In["Requête / Événement Sensoriel"] --> R1{"System 1: Reflex Core (Rust)\nOracle Formel & Mémoire Plastique"}
    R1 -- "Guarantee >= 0.82 (0 Jeton, <1ms)" --> OutFast["Réponse / Action Instantanée"]
    R1 -- "Cache Miss" --> Epistemic["Moteur Épistémique & Socratique (VOI)\nAuto-inspection locale avant d'interroger l'utilisateur"]
    Epistemic --> EFE["Politique à Énergie Libre Attendue Minimale (EFE)\nÉquilibre Valeur Pragmatique vs Gain Épistémique"]
    EFE --> Exec["Exécution Multi-Agents / DAG Parallèle"]
    Exec --> Check{"Résultat ?"}
    Check -- "Erreur Runtime" --> Heal["Gouverneur d'Auto-Réparation & Forge d'Outils\nGarde AST + Vérification déterministe en Bac à Sable (fnv64)"]
    Heal --> Exec
    Check -- "Succès Confirmé" --> Distill["Compilateur de Raccourcis & Mise à Niveau Gödelienne\nPromotion en Réflexe Zéro-Jeton par Dominance de Pareto"]
    Distill --> OutFast
```

- **Enquête épistémique active et calcul de la VOI (`agency-thought/src/socratic/inquiry.rs`)** : avant d'interrompre l'utilisateur avec des questions, Nuxiva calcule la *Value of Information* (`VOI` en points de base) des hypothèses ouvertes et planifie des sondes d'auto-inspection locale (`Filesystem`, `CodeIndex`, `NetworkDiscovery`, `MemoryGraph`, `EnvironmentConfig`). Seules les décisions irréversibles à fort impact sont remontées à l'utilisateur.
- **Active Inference & Génération autonome d'objectifs (`agency-thought/src/agi/mod.rs`)** : à chaque transition état-action (`WorldTransition`), le noyau compare l'état prédit à l'état observé, mesure la surprise bayésienne (`surprise_bps`) et l'incertitude épistémique, et génère de lui-même un objectif d'étude (`IntrinsicGoal`) lorsque la surprise dépasse le seuil critique. Les politiques sont sélectionnées en minimisant l'énergie libre attendue (*Expected Free Energy*), en équilibrant utilité pragmatique, gain d'information, latence et coût en jetons.
- **Auto-amélioration gödelienne à dominance de Pareto (`AutonomousAgiKernel::evaluate_godel_upgrade`)** : une nouvelle stratégie algorithmique ne remplace la stratégie active que si elle est accompagnée d'une empreinte de vérification déterministe en bac à sable (`fnv64`) et démontre une dominance mathématique de Pareto stricte (précision non inférieure, latence et jetons non supérieurs, et amélioration stricte sur au moins un axe ou sur la complexité de Kolmogorov en octets).
- **Forge d'outils en bac à sable et boucle d'auto-réparation (`agency-forge/src/sandbox/`, `agency-forge/src/healing/`, `server/features/continuous_learning/learning_loop.py`)** : lorsqu'un agent échoue ou qu'un outil manque, Nuxiva classe la cause (`MissingCapability`, `SchemaDrift`, `EndpointRelocated`, `AuthExpired`, `SandboxGuardViolation`), synthétise le code, le valide via la garde AST et ne l'active que si tous les cas de test déterministes réussissent en moins de `4000 ms` dans le bac à sable isolé.
- **Compilateur de raccourcis sans jetons (`reflex-core/src/shortcut_compiler.rs`)** : les résolutions lentes du modèle linguistique qui se répètent avec un résultat confirmé sont regroupées via des embeddings n-grammes normalisés L2 à 1024 dimensions et promues automatiquement en réflexes instantanés dans la mémoire plastique, sans consommer de jetons lors des appels suivants.

### 4.3 Couche native Rust (155 Crates avec `unsafe_code = "forbid"`)

Le workspace Rust dans `native/` regroupe **155 crates natifs** compilés avec `unsafe_code = "forbid"` et des règles Clippy interdisant `unwrap`, `expect`, `panic`, `indexing_slicing` et `arithmetic_side_effects` : bus de messages, analyse de paquets pour le pare-feu (`netguard`), proxy de sortie (`egress`), réplication CRDT entre nœuds (`crdt-core`), DSP audio (`audio-dsp`), mot d'activation et traitement vocal full-duplex (`wakeword-core`, `ear-core`, `duplex-core`), reconnaissance faciale et des gestes (`face-core`, `gesture-core`), oracle formel sans hallucination et moteur de réflexes (`reflex-core`), moteurs d'initiative et de réflexion (`initiative-core`, `proactivity-core`, `reflect-core`), moteur de l'agence de projet (`agency-domain`, `agency-planner`, `agency-scheduler`, `agency-thought`, `agency-forge`, `agency-foresight`, `agency-ledger` chaîné par HMAC, `agency-codeindex`, `agency-daemon`) et `core_brain`. La liste complète des crates se trouve dans `native/Cargo.toml`.

### 4.4 Pipeline d'installation

```mermaid
flowchart LR
    A[install.sh] --> B[nuxiva-supervisor]
    B --> C[Analyse matérielle]
    C --> D[Paquets système]
    D --> E[Isolation]
    E --> F[Build native]
    F --> G[Sens et modèles]
    G --> H[Core et services]
    H --> I[(Assistant en ligne)]
```

`install.sh` n'installe que le superviseur. Le superviseur exécute ensuite les étapes d'installation définies dans `installer_wizard/backend/steps.py` (scripts dans `scripts/os/steps/`), affiche la progression à l'écran et rend l'assistant utilisable le plus tôt possible pendant que les gros téléchargements se poursuivent en arrière-plan. Les étapes non critiques peuvent échouer sans bloquer les autres et sont relancées ou réparées automatiquement.

---

## 5. Modèle de sécurité

| Couche | Mécanisme |
| :--- | :--- |
| Authentification | Connexion administrateur via Linux PAM (service `nuxiva-admin`), réservée aux comptes administratifs ; cookies de session HTTP-only signés par HMAC avec expiration ; limitation des tentatives de connexion |
| Intégrité des requêtes | Validation de l'origine et de l'hôte, en-tête dédié sur les appels qui modifient l'état, Content Security Policy stricte avec Trusted Types |
| Protection du premier démarrage | L'assistant de configuration n'est accessible que depuis le réseau local et seulement tant que la configuration n'est pas terminée |
| Autorisation | Validations obligatoires pour les actions à risque, biométrie vocale facultative, visibilité des données privées par personne |
| Exécution du code | Le code généré ne s'exécute que dans le sandbox broker, sans réseau ni accès à l'hôte par défaut, éventuellement sous gVisor ou dans des micro-VM Firecracker |
| Réseau | Trafic sortant de la sandbox via le proxy Rust (hôtes autorisés uniquement, adresses privées et de bouclage refusées) ; analyse native des paquets pour le pare-feu ; règles du pare-feu testées sur un `nftables` réel en CI |
| Ports et TLS | Application publique uniquement sur 80 et 443 ; bureau d'administration, API REST et serveur MCP uniquement sur 8080, toujours en HTTPS automatique (autorité locale, TLS 1.2/1.3, ECDHE avec AES-GCM ou ChaCha20-Poly1305, HSTS) ; le pare-feu de base n'ouvre 8080 qu'aux réseaux privés et VPN. Voir [docs/fr/reference/hardware-and-ports.md](docs/fr/reference/hardware-and-ports.md) |
| Secrets | Identifiants cloud dans un coffre-fort chiffré sous `/etc/nuxiva/` ; secrets effacés de la mémoire dans le code natif |
| Services | Les services isolés (Core, agence, netguard) tournent avec des utilisateurs dédiés ou dynamiques, `NoNewPrivileges`, des capacités restreintes et un durcissement `ProtectSystem` |
| Mises à jour | Seules les révisions dont les vérifications CI ont réussi sont installées ; les révisions défaillantes sont annulées automatiquement |
| Code natif | `unsafe_code = "forbid"` sur tout le workspace ; Clippy interdit `unwrap`, `expect` et `panic` |

Les vulnérabilités doivent être signalées en privé comme décrit dans [SECURITY.md](SECURITY.md).

---

## 6. Installation

### Prérequis

| | Minimum | Recommandé |
| :--- | :--- | :--- |
| Système d'exploitation | Debian 12 ou Ubuntu 22.04+ | Dernière Debian stable ou Ubuntu LTS |
| Architecture | x86_64 ou arm64 | x86_64 avec AVX2 |
| CPU | 4 cœurs | 8+ cœurs |
| Mémoire | 8 Go | 16–32 Go |
| Stockage | 30 Go | 100+ Go NVMe |
| GPU | Non requis (modèles CPU quantifiés) | NVIDIA avec 8 Go+ de VRAM |
| Périphériques | Aucun (headless) | Microphone, haut-parleurs, webcam, écran |

Les machines plus modestes peuvent utiliser un nœud Ollama distant ou des modèles cloud. Sous Windows, utilisez WSL2 ou le script expérimental `install.ps1`. La matrice de compatibilité matérielle et de performances de la communauté est disponible dans [docs/fr/reference/hardware-and-ports.md](docs/fr/reference/hardware-and-ports.md).

### Installation en une commande

```bash
curl -fsSL https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh | sudo bash
```

Sans `curl` (systèmes minimaux) :

```bash
wget -qO- https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh | sudo bash
```

L'installateur vérifie d'abord le système (version, architecture, droits d'administrateur, espace libre, connexion et sources des paquets) et s'arrête avec un message clair et traduit s'il manque quelque chose. Il fixe le commit exact à installer et vérifie l'installateur téléchargé avec l'empreinte publiée par GitHub avant de l'exécuter : s'ils ne correspondent pas, rien n'est exécuté. Le relancer est sans risque et reprend ou répare l'installation.

### Inspecter avant d'exécuter

```bash
curl -fsSLo install.sh https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh
less install.sh
sudo bash install.sh --check   # vérifications seulement, n'installe rien
sudo bash install.sh
```

Options : `--check` lance seulement les vérifications, `--branch <nom>` installe une autre branche, `--ref <commit>` installe un commit précis, `--sha256 <hash>` exige en plus une empreinte obtenue de façon indépendante.

### Installation depuis un clone

```bash
sudo git clone https://github.com/AprileNunzio/Nuxiva.git /opt/Nuxiva
cd /opt/Nuxiva
sudo bash install.sh
```

### Désinstallation

```bash
sudo nuxivactl uninstall           # supprime programme, services et fichiers système, conserve les données
sudo nuxivactl uninstall --purge   # supprime aussi données, clés et comptes de service
```

Si `nuxivactl` n'est pas disponible :

```bash
curl -fsSL https://raw.githubusercontent.com/AprileNunzio/Nuxiva/main/install.sh | sudo bash -s -- --uninstall
```

Ollama, Docker et les paquets système restent installés, car d'autres programmes peuvent les utiliser.

### Premier démarrage

1. Ouvrez `http://<hôte>/` depuis n'importe quel appareil du réseau local. L'écran affiche la progression de l'installation et devient l'assistant dès qu'il est prêt ; aucun redémarrage n'est nécessaire.
2. Complétez l'assistant facultatif sur `http://<hôte>/setup` : langue, réseau, composants, moteur d'intelligence artificielle (local, distant ou cloud), nom de l'assistant, microphone et voix. Les choix sont enregistrés de manière atomique et survivent aux coupures de courant.
3. Ouvrez le bureau d'administration sur `https://<hôte>:8080/` et connectez-vous avec un compte administrateur Linux.

---

## 7. Exploitation

### Ligne de commande

```bash
nuxivactl status          # phase, progression et état des étapes
nuxivactl background      # téléchargements en file d'attente
nuxivactl logs [source]   # install, supervisor, core, ollama, voice, vision, ear
nuxivactl setup-code      # code d'appairage pour l'assistant de configuration
nuxivactl version         # révision installée
sudo nuxivactl update     # installe la dernière révision validée par la CI
sudo nuxivactl force-upgrade [branche]
sudo nuxivactl repair     # répare une installation endommagée
sudo nuxivactl uninstall  # supprime Nuxiva (ajoutez --purge pour effacer les données)
```

### Mises à jour et récupération

Le programme de mise à jour (`installer_wizard/backend/updater.py`) n'installe une révision qu'après la réussite de ses vérifications CI. Une révision qui ne démarre pas est marquée comme défectueuse et `nuxiva-rollback.service` restaure la dernière révision fonctionnelle. Si le système ne peut pas démarrer du tout, une page en mode sans échec et un script de réparation sont servis à la place.

### Ports réseau

| Port | Service |
| :---: | :--- |
| 80 | Écran principal, kiosque, assistant d'installation, chat (application publique, sans `/admin`) |
| 8080 | Bureau d'administration, API REST, serveur MCP (`/mcp`), toujours en HTTPS automatique ; réseaux privés et VPN uniquement |
| 443 | Application publique en HTTPS avec le certificat généré localement |
| 8443 | API du Core (interne) |
| 11434 | Ollama, en écoute sur l'interface de bouclage |

### Services et chemins

Les unités systemd sont définies dans `scripts/os/systemd/` (supervisor, core, sandbox, netguard, agency, ear, vision, voice, rollback).

| Chemin | Contenu |
| :--- | :--- |
| `/opt/Nuxiva` | Code de l'application |
| `/etc/nuxiva/nuxiva.env` | Configuration (variables `NUXIVA_*`) |
| `/etc/nuxiva/` | Clés, certificats et coffre-fort chiffré |
| `/var/lib/nuxiva/` | État de l'application |
| `/var/log/nuxiva/` | Journaux d'installation et d'audit |

---

## 8. Configuration

La configuration est stockée sous forme de variables `NUXIVA_*` dans `/etc/nuxiva/nuxiva.env` et se modifie depuis le bureau d'administration (Panneau de configuration → Paramètres système). Chaque module déclare ses propres paramètres dans son `feature.json`, de sorte que les nouvelles options apparaissent automatiquement dans l'interface.

Paramètres courants :

| Variable | Rôle |
| :--- | :--- |
| `NUXIVA_UI_LANG` | Langue de l'interface (`en`, `it`, `fr`, `es`) |
| `NUXIVA_OLLAMA_URL` | Utiliser un nœud Ollama distant au lieu du nœud local |
| `NUXIVA_ALLOWED_HOSTS` | Noms d'hôte supplémentaires acceptés par le contrôle d'origine |
| `NUXIVA_PUBLIC_PORT`, `NUXIVA_ADMIN_PORT` | Remplacent les ports par défaut |

Les fournisseurs de modèles cloud s'ajoutent depuis l'application **Brain**. Ils sont facultatifs, s'insèrent dans la même liste de priorité que les modèles locaux et peuvent être restreints par tâche grâce aux profils de confidentialité.

---

## 9. Étendre Nuxiva

Un agent est un dossier dans `installer_wizard/agenti/<catégorie>/<id>/`, ou dans `/var/lib/nuxiva/agenti/<catégorie>/<id>/` pour les agents installés localement. Le superviseur le découvre seul ; `python -m agenti nuovo` crée le squelette complet . La structure est décrite dans [installer_wizard/agenti/README.md](installer_wizard/agenti/README.md).

Les widgets suivent le même schéma dans `installer_wizard/agenti/<…>/<agent>/widget/<id>/` (`widget.json`, `widget.js`, `widget.css`, `language/`). Le superviseur découvre modules et widgets au démarrage ; les outils sont mis à la disposition de l'agent, de l'équipe de spécialistes et des clients MCP externes sans câblage supplémentaire.

Des serveurs MCP externes peuvent être connectés comme sources d'outils, et Nuxiva expose ses propres outils, ressources et prompts en tant que serveur MCP sur le port 8080 (voir `installer_wizard/MCP.md`).

---

## 10. Normes d'ingénierie

| Domaine | Norme |
| :--- | :--- |
| Architecture | Clean Architecture, séparation des responsabilités, colocalisation par fonctionnalité, fichiers courts à responsabilité unique |
| Python | Python 3.11+, services FastAPI typés, vérifications de syntaxe et `pyflakes` à chaque push |
| Rust | Edition 2024, `unsafe_code` interdit sur tout le workspace, Clippy `all` en erreur, `rustfmt` obligatoire |
| Web | React et TypeScript, CSP stricte, i18n complète sans texte codé en dur, mises en page responsives |
| Gestion des erreurs | Exceptions gérées aux frontières des E/S, du réseau et du stockage ; gestionnaires globaux ; les erreurs ne sont jamais ignorées silencieusement |
| Tests | Tests unitaires et d'API pour le superviseur, le Core et la sandbox ; tests de parité native ; tests Rust ; règles du pare-feu sur un `nftables` réel ; tests du client web |
| CI | `.github/workflows/ci.yml` exécute toutes les vérifications à chaque push ; des workflows dédiés construisent le bundle web et l'assistant Windows |

---

## 11. Projet

- **Site web :** [nunziotech.com](https://nunziotech.com/)
- **Communauté :** [GitHub Discussions](https://github.com/AprileNunzio/Nuxiva/discussions) · [Good First Issues](https://github.com/AprileNunzio/Nuxiva/labels/good%20first%20issue)
- **Contribuer :** voir [CONTRIBUTING.md](CONTRIBUTING.md) et le [Code de conduite](CODE_OF_CONDUCT.md).
- **Sécurité :** voir [SECURITY.md](SECURITY.md) ou signaler en privé via *Security → Report a vulnerability*.
- **Logiciels tiers :** voir [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- **Licence :** [Nuxiva Personal and Commercial License 1.0](LICENSE) (**gratuit pour un usage personnel à domicile**). Les révisions antérieures distribuées sous licence MIT restent couvertes par [LICENSE-MIT-LEGACY](LICENSE-MIT-LEGACY).

### Contributeurs

<a href="https://github.com/AprileNunzio/Nuxiva/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=AprileNunzio/Nuxiva" alt="Contributeurs de Nuxiva" />
</a>

### Star History

Si Nuxiva vous est utile, pensez à laisser une ⭐ sur GitHub pour aider d'autres personnes à découvrir le projet !

<a href="https://www.star-history.com/#AprileNunzio/Nuxiva&Date">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=AprileNunzio/Nuxiva&type=Date&theme=dark" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=AprileNunzio/Nuxiva&type=Date" />
   <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=AprileNunzio/Nuxiva&type=Date" />
 </picture>
</a>

### Soutenir le projet

Si Nuxiva vous est utile, vous pouvez soutenir son développement :

<p align="center">
  <a href="https://www.paypal.com/paypalme/NunzioAprile">
    <img src="https://img.shields.io/badge/Donate-PayPal-00457C?style=for-the-badge&logo=paypal&logoColor=white" alt="Faire un don avec PayPal">
  </a>
</p>

---

<sub>**Mention sur les marques et l'indépendance :** Nuxiva est un projet logiciel indépendant créé par NunzioTech. Il n'implique aucune affiliation, parrainage ou approbation de la part de sociétés de cinéma, de divertissement ou de médias, ni d'aucune marque. Toutes les marques tierces appartiennent à leurs propriétaires respectifs.</sub>
