# Codegraph — carte des modules

Maintenu via le skill `codegraph`. Toute PR qui ajoute un crate, un module racine ou une dépendance inter-crates met ce fichier à jour. Architecture : [ADR 0001](adr/0001-architecture.md).

## Graphe cible

```mermaid
graph TD
  daemon[applinker<br/>résident] --> core
  daemon --> config
  daemon --> ipc
  daemon --> log
  daemon --> platform
  platform --> core
  platform --> log
  config --> core
  ipc --> core
  ui[applinker-ui<br/>Tauri] --> ipc
  ui --> config
  ui --> platform
  ui -. pipe nommé .-> daemon
```

## Dépendances autorisées (crates)

| Crate ↓ peut dépendre de → | core | config | ipc | log | platform | daemon |
|---|---|---|---|---|---|---|
| **core** | — | ❌ | ❌ | ❌ | ❌ | ❌ |
| **config** | ✅ | — | ❌ | ✅ | ❌ | ❌ |
| **ipc** | ✅ (types) | ❌ | — | ❌ | ❌ | ❌ |
| **log** | ❌ | ❌ | ❌ | — | ❌ | ❌ |
| **platform** | ✅ | ❌ | ❌ | ✅ | — | ❌ |
| **daemon** | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **ui** (Tauri) | ✅ (types) | ✅ | ✅ | ✅ | ✅ | ❌ |

Règles : `core` est pur (aucune I/O, seule dépendance externe : `serde`) ; aucun cycle ; seul `daemon` connaît tout le monde ; l'UI ne parle au résident que par `ipc` (elle lit et écrit la configuration via `config`, puis demande au résident de la recharger).

## Graphe réel

_Généré par `python3 tools/codegraph.py` (vérifié en CI : arêtes interdites, table à jour). Dépendances normales uniquement._

<!-- codegraph:start -->
| Crate | Dépend de (workspace) | Dépendances externes |
|---|---|---|
| core | — | serde |
| config | core | serde_json |
| ipc | — | serde, serde_json |
| log | — | log |
| platform | core | log, windows (Windows uniquement) |
| daemon (`applinker`) | core, config, ipc, log, platform | log |
<!-- codegraph:end -->

## Modules

| Module | Rôle |
|---|---|
| `core::expand` | Expansion des variables d'environnement dans les chemins de la config (lecture injectée). |
| `core::model`, `core::validate` | Modèle de configuration et validation (pur). |
| `core::profile` | Profils (#159) : bascule pure (contenu actif à la racine, autres rangés), cohérence. |
| `core::engine` (`folders`, `manual`, `instances`, `launch`, `signature`) | RuleEngine pur : machine à états des dossiers, actions manuelles, processus suivis et origine, file de lancement (délais, grâce, tentatives), correspondance des signatures. |
| `config` (`lib`, `migrate`, `merge`) | `ConfigStore` : chargement avec repli, migrations, écriture atomique, champs inconnus conservés. |
| `platform::shell` | Contrat pur entre la boucle de messages et le résident (`ShellHandler`, `System`, `ShellEvent`, `TrayView`). |
| `platform::autostart` (+ `windows::autostart`) | Démarrage avec Windows : entrée `HKCU\…\Run`, respect de `StartupApproved` ; retrait complet à la désinstallation. |
| `platform::appearance` (+ `windows::appearance`) | Accent système (palette du registre) et disponibilité de Mica, pour l'interface. |
| `platform::tree` | Arbre des processus : seule la racine d'une app multi-processus est retenue. |
| `platform::icons` | Icônes tray intégrées (PNG rendus par `tools/render-tray-icons.js`), choix de taille. |
| `platform::windows::{process, launch}` + `platform::cmdline` | Contrôleur : lancement (exe avec ligne de commande échappée, URI, AUMID), vérification d'identité (PID + création + chemin), `WM_CLOSE`, arrêt forcé vérifié, instantané des processus. |
| `platform::windows::event_loop` | Fenêtre cachée et boucle de messages unique ; implémente `System` (lancer, fermer, instantané, échéance) ; shell hook, veille, déverrouillage. |
| `platform::windows::{monitor, waits}` | Surveillance : démarrages par le shell hook filtrés par nom d'image, fins par `RegisterWaitForSingleObject` (rappel → message), arrêt forcé différé. |
| `platform::windows::{tray, flyout, instance, system}` | Icône et menu de notification ; mini-menu GDI (#174, contenu et mise en page pures dans `platform::flyout`, couleurs dans `platform::palette` générées par `tools/tokens.js`) ; mutex d'instance unique ; thème, langue, DPI. |
| `daemon::lifecycle` | Étapes d'installation Velopack (`--veloapp-*`) traitées avant tout le reste : à la désinstallation, arrêt du résident (`Request::Quit`) et de la fenêtre, retrait du démarrage avec Windows, données conservées ou supprimées au choix. |
| `daemon::resident` | Relie boucle, moteur et contrôleur : exécute les commandes du moteur, réinjecte leurs résultats, arme l'unique échéance, filet de sécurité à 60 s seulement pour les apps sans fenêtre. |
| `ipc` | Protocole résident ⇄ interface : demandes (état, rechargement, ouvrir/fermer un dossier, pause, activité), réponses, trames préfixées par leur longueur, version (R-I1/R-I2), échange côté client. Pur. |
| `platform::discover` (+ `windows::discover`) | « Détecter le bon processus » (#117) : lancement puis observation bornée (30 s) des nouveaux processus, classement pur des candidats. Appelé par `applinker-ui` à la demande ; jamais par le résident. |
| `platform::{catalog, png}` (+ `windows::catalog`) | Sélecteur d'apps de l'interface : apps installées (`shell:AppsFolder`, bureau et Store, exécutable du manifeste pour la détection), apps à fenêtre ouverte, fichier choisi (`IFileOpenDialog`), « Enregistrer sous » (`IFileSaveDialog`, export du diagnostic), icônes en PNG. Appelé à la demande par `applinker-ui` seulement ; jamais par le résident. |
| `platform::windows::{pipe, user}` | Pipe nommé `AppLinker-<SID>` réservé à l'utilisateur, en E/S asynchrones réveillant la boucle (aucun thread) ; connexion côté interface avec vérification du propriétaire du serveur. |
| `daemon::requests` | Réponses du résident aux demandes de l'interface. |
| `daemon::activity` | Journal d'activité borné (50 actions) : ouvertures et fermetures de dossiers, lancements, échecs avec raison ; alimenté par les événements traités, rien de périodique. |
| `log` | Journal fichier rotatif (3 × 1 Mo), horodatage UTC sans dépendance. `log::crash` : rapport local à chaque panique (`crash-*.txt`, 5 gardés), signalé une fois au lancement suivant. `log::diagnostic` : diagnostic exportable (configuration, journaux, rapports, chemins personnels masquables) en zip sans compression ni dépendance. |
| `daemon::menu` | Entrées du menu consacrées aux dossiers (#129) : état observé d'un dossier (fermé, ouverture, partiel, ouvert, fermeture) et action directe qui en découle ; cases « Activé ». Pur. |
| `daemon::strings`, `daemon::host` | Textes FR/EN du menu ; services du poste (ouvrir l'interface, enregistrer l'activation d'un dossier en relisant le fichier). |

## Interface (`ui/`, hors espace de travail Cargo)

`applinker-ui` (Tauri 2 + Svelte 5) est un espace de travail séparé (`ui/src-tauri`) : la CI Linux du cœur ne dépend pas de WebKitGTK et le résident ne voit jamais l'arbre de Tauri. Dépendances internes : `core` (types), `config` (lecture/écriture atomique, champs inconnus conservés), `ipc` (état et activité du résident, rechargement, ouvrir/fermer un dossier), `platform` (apparence, connexion au pipe, catalogue d'apps et icônes), `log` (journal `logs\\ui\\`, erreurs de la page comprises). Côté Rust : `store` (configuration), `resident` (IPC), `about` (version, dossier des journaux, export du diagnostic), `picker` (sélecteur d’apps, appels Windows sur un fil bloquant), `appearance`, `window`, `placement` (position et taille rendues à l’ouverture si encore sur un écran, écrites une fois à la fermeture dans `ui-window.json`), `update` (mise à jour automatique, ADR 0002 : mode `--update` sans fenêtre ; manifeste Velopack vérifié par signature minisign, paquets filtrés, anti-rétrogradation, attente de la fin d'une fermeture de dossier par l'IPC). Front : `ui/src/lib` (tokens générés, composants, thème, `model` pur et testé, `shortcuts` (raccourcis clavier, purs et testés), `i18n` FR/EN, `backend`), `ui/src/folders` (écran Dossiers, premier lancement, activité), `ui/src/settings` (Paramètres), `ui/src/picker` (sélecteur d’apps : recherche pure et testée, données gardées le temps de la fenêtre ; ajout par glisser-déposer), `ui/src/gallery` (galerie du design system, `?gallery`).
