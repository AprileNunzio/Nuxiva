[🇬🇧 English](../../en/adr/0003-extension-points-and-provider-chains.md) · [🇮🇹 Italiano](../../it/adr/0003-extension-points-and-provider-chains.md) · **[🇫🇷 Français]** · [🇪🇸 Español](../../es/adr/0003-extension-points-and-provider-chains.md)

# ADR-0003 : Points d'extension, chaînes de fournisseurs et dépôts externes

- **Statut** : Accepté, étapes 1-4 mises en œuvre · **Date** : 2026-12-16

## 1. En termes simples (pour tous)
Chaque partie de Nuxiva qui peut être réalisée de plusieurs façons (un widget, une source de données, un outil, un agent, une méthode de raisonnement, un algorithme comme la lecture de plaques) devient un **slot**. Chaque slot contient une liste ordonnée de **fournisseurs** : le défaut d'abord, puis autant de solutions de repli que vous voulez. Vous gérez ces listes depuis la page d'administration sur le port `8080`. Chacun peut publier ses fournisseurs dans un dépôt externe et vous pouvez les installer à vos risques. Nuxiva fonctionne entièrement seul, sans aucun dépôt.

## 2. Décision
- **Un seul concept** : le point d'extension (slot) avec un contrat typé d'entrée et de sortie. Les slots anatomiques existants deviennent le premier type de slot.
- **Un seul format de paquet** : un dossier avec manifeste (`manifest.toml`), distribuable en archive `.nxpkg` signée ou installable depuis une release GitHub identifiée par un tag **et** un hash de commit vérifié.
- **Chaînes de fournisseurs** : chaque slot enregistre une chaîne ordonnée (défaut, repli 1..N). Le dispatcher la parcourt en cas d'erreur, de délai dépassé ou de sortie rejetée et enregistre des statistiques par fournisseur. Aujourd'hui il ne se replie que sur un unique défaut.
- **Dépôts externes** : un dépôt publie un index signé (paquets, versions, hash, signataires). Nuxiva le télécharge, le vérifie et le met en cache. L'utilisateur installe, configure et ordonne les fournisseurs depuis la `8080`.
- **Configuration depuis la `8080`** : choix du fournisseur par slot, paramètres, API supplémentaires et changement de fournisseur. Les clés API ne sont stockées que dans le coffre chiffré.

## 3. État actuel du code
- Slots anatomiques avec algorithme actif et par défaut : `installer_wizard/backend/anatomy_scanner.py` ; sélection, profils, Auto-Fit et tests de conformité dans `anatomy_api.py`.
- Repli à un seul niveau avec délai maximal : `anatomy_dispatcher.py`.
- Vérification `.nxpkg` (sommes de contrôle, signature Ed25519, empreinte du signataire, permissions déclarées, chemins sûrs, installation atomique) : `nxpkg.py`.
- Dépôts du Store (URL, état actif, liste de paquets en cache) : `agenti/infrastruttura/store/repositories.py`.
- Widgets, agents et skills ont leur propre découverte (par exemple `widget/<id>/widget.json`) en dehors du modèle de slots.

## 4. Lacunes
1. Seuls les algorithmes anatomiques sont remplaçables. Widgets, sources, outils, agents et raisonnements n'ont ni slot ni chaîne de repli.
2. Le repli n'a qu'un niveau.
3. Les dépôts ne sont pas un index distant vérifié : pas d'index signé, de versions ni de mises à jour.
4. Pas de choix de confiance pour les auteurs, ni de distinction entre paquets officiels, de confiance et non fiables dans le parcours d'installation.
5. Les permissions réseau ne couvrent que les algorithmes ; widgets et sources ne déclarent pas d'hôtes.
6. Pas d'endroit unique pour la configuration et les identifiants des fournisseurs.

## 5. Modèle de sécurité
**Principes** : refus par défaut, moindre privilège, tout artefact externe vérifié avant usage, chaque changement journalisé dans le registre mesh ; les lois immuables et les contrôles de sécurité ne peuvent jamais être contournés par un paquet ni par l'utilisateur.

### 5.1 Niveaux de confiance
| Niveau | Signification | Parcours d'installation |
| :--- | :--- | :--- |
| Officiel | Signé avec la clé Nuxiva livrée avec le système | Normal |
| Auteur de confiance | Signé par une clé que l'administrateur a explicitement approuvée (empreinte affichée) | Revue des permissions |
| Non fiable | Non signé ou signataire inconnu | Avertissement de risque explicite, confirmation saisie, désactivé par défaut |

### 5.2 Menaces et contre-mesures
| Menace | Contre-mesure | Couvert aujourd'hui |
| :--- | :--- | :--- |
| Paquet malveillant ou altéré (chaîne d'approvisionnement) | Sommes SHA-256 obligatoires, signature Ed25519 vérifiée contre une liste de signataires de confiance, hash de commit épinglé pour les installations GitHub, aucune mise à jour automatique sans revue | Sommes, signature et chemins oui ; liste de signataires non appliquée par le point d'installation |
| Dépôt malveillant | Index signé, interrupteur par dépôt, limites de taille et de nombre, aucune exécution lors du téléchargement de l'index | Partiel |
| SSRF et sortie réseau non maîtrisée | Résoudre et valider l'IP de destination après le DNS, refuser boucle locale, réseaux privés, lien local et métadonnées, aucune redirection vers d'autres hôtes, liste d'hôtes autorisés par fournisseur via le proxy de sortie Rust | Seuls deux hôtes de métadonnées bloqués |
| Escalade de privilèges depuis la `8080` | Contrôle du rôle admin plus permission fine pour installations et changements de fournisseur, ré-authentification pour les actions à risque, entrée de registre à chaque modification | Contrôle admin, en-tête CSRF et registre oui ; pas de ré-authentification |
| Authentification faible et CSRF | Cookie de session `HttpOnly`, `SameSite`, `Secure` ; en-tête personnalisé sur chaque changement d'état ; contrôle Origin ; limitation des tentatives et verrouillage | Attributs du cookie et en-tête oui ; contrôle Origin seulement sur les routes de configuration |
| Fuite de secrets et de clés API | Chiffrement dans le coffre, jamais journalisées, jamais renvoyées au navigateur, jamais transmises à un fournisseur non fiable sauf celui auquel elles appartiennent | Le coffre existe ; gestion des clés par fournisseur à définir |
| Retour arrière et rétrogradation | La version doit augmenter sauf confirmation de l'admin, version précédente conservée pour un retour en un clic, index signé avec version minimale | Pas de contrôle de version ; sauvegarde supprimée juste après l'installation |
| Déni de service | Limites de taille compressée et décompressée, limite du nombre de fichiers, délai par fournisseur, limites CPU et mémoire, plafond de concurrence, coupe-circuit après échecs répétés | Limite compressée et délai ; pas de limite décompressée, les threads expirés continuent |
| Exécution de code dans le serveur | Le code tiers s'exécute dans un processus séparé sous bac à sable (gVisor/Firecracker), jamais dans le processus du superviseur | Seulement un audit statique AST, le code s'exécute dans le processus |
| Actionneurs physiques | Les paquets ne peuvent pas piloter d'actionneurs dans les domaines senses, mind et immune ; les fournisseurs d'actionneurs exigent une approbation explicite séparée | Règle par domaine présente |

### 5.3 Faiblesses déjà présentes dans le code (liste seulement, rien n'a été modifié)
1. `POST /api/anatomy/algorithms/install` appelle `install_nxpkg` sans liste de signataires de confiance et sans exiger de signature : les paquets non signés s'installent, et un paquet signé par n'importe quelle clé incluse dans l'archive est considéré de confiance.
2. Le Python tiers est exécuté dans le processus du superviseur (`exec_module`) après un simple contrôle statique AST. Ce contrôle est contournable (par exemple accès par attribut aux builtins ou `importlib`) et le code de niveau module s'exécute avant l'application du délai.
3. Un algorithme expiré continue de tourner dans son thread, des appels répétés peuvent donc épuiser les quatre workers.
4. La validation de l'URL du dépôt accepte `http` et `file` et ne bloque que deux hôtes de métadonnées. Boucle locale, réseaux privés, DNS rebinding et redirections ne sont pas gérés, et la liste des paquets est acceptée depuis le corps de la requête du client.
5. L'extraction contrôle la taille du fichier compressé mais pas la taille décompressée ni le nombre de fichiers (zip bomb).
6. Réinstaller un paquet écrase la version précédente sans comparaison de versions, et la sauvegarde est supprimée immédiatement.
7. Le contrôle Origin est appliqué sur les routes de configuration mais pas dans `require_admin`, qui ne s'appuie que sur `SameSite=Lax` et l'en-tête personnalisé.
8. Les installations sont écrites dans le registre, mais aucune ré-authentification n'est demandée avant d'installer du code.

## 6. Ordre de mise en œuvre
1. Approuver ce manifeste et le contrat de slot (ce document).
2. Chaînes de fournisseurs à plusieurs niveaux dans le dispatcher et dans l'état utilisateur enregistré.
3. Page Fournisseurs de la `8080` : ordre de défaut et de repli pour les slots existants, ANPR inclus.
4. Index de dépôt signé, versions, écran de confiance des signataires, installation depuis une release GitHub avec hash de commit.
5. Permissions réseau par fournisseur via le proxy de sortie (débloque les widgets pollens et transports de l'issue #76).
6. Exécution en processus séparé sous bac à sable pour le code tiers et correction des points de la section 5.3.
7. Migrer widgets, sources, outils, agents et raisonnements sous les slots, un domaine à la fois.
