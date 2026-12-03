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
| **ui** (Tauri) | via `ipc` | ❌ | ✅ | ❌ | ❌ | ❌ |

Règles : `core` est pur (aucune I/O, seule dépendance externe : `serde`) ; aucun cycle ; seul `daemon` connaît tout le monde ; l'UI ne parle au résident que par `ipc`.

## Graphe réel

_Généré par `python3 tools/codegraph.py` (vérifié en CI : arêtes interdites, table à jour). Dépendances normales uniquement._

<!-- codegraph:start -->
| Crate | Dépend de (workspace) | Dépendances externes |
|---|---|---|
| core | — | serde |
| config | core | serde_json |
| ipc | — | — |
| log | — | log |
| platform | core | log, windows (Windows uniquement) |
| daemon (`applinker`) | core, config, ipc, log, platform | log |
<!-- codegraph:end -->

## Modules

| Module | Rôle |
|---|---|
| `core::expand` | Expansion des variables d'environnement dans les chemins de la config (lecture injectée). |
| `core::model`, `core::validate` | Modèle de configuration et validation (pur). |
| `core::engine` (`folders`, `instances`, `launch`, `signature`) | RuleEngine pur : machine à états des dossiers, processus suivis et origine, file de lancement (délais, grâce, tentatives), correspondance des signatures. |
| `config` (`lib`, `migrate`, `merge`) | `ConfigStore` : chargement avec repli, migrations, écriture atomique, champs inconnus conservés. |
| `platform::shell` | Contrat pur entre la boucle de messages et le résident (`ShellHandler`, `TrayView`, `ShellEvent`). |
| `platform::autostart` (+ `windows::autostart`) | Démarrage avec Windows : entrée `HKCU\…\Run`, respect de `StartupApproved`. |
| `platform::icons` | Icônes tray intégrées (PNG rendus par `tools/render-tray-icons.js`), choix de taille. |
| `platform::windows::{process, launch}` + `platform::cmdline` | Contrôleur : lancement (exe avec ligne de commande échappée, URI, AUMID), vérification d'identité (PID + création + chemin), `WM_CLOSE`, arrêt forcé vérifié, instantané des processus. |
| `platform::windows::{tray, instance, system}` | Fenêtre cachée, icône et menu, boucle de messages ; mutex d'instance unique ; thème, langue, DPI. Seul code `unsafe`. |
| `daemon::resident` | État affiché (actif, suspendu, erreur) et réaction aux commandes du menu. |
| `log` | Journal fichier rotatif (3 × 1 Mo), horodatage UTC sans dépendance. |
| `daemon::strings`, `daemon::opener` | Textes FR/EN du menu ; ouverture de l'interface. |
