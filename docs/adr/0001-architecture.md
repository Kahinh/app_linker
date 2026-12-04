# ADR 0001 — Architecture d'App Linker

- **Statut** : accepté
- **Date** : 2026-12-03
- **Issue** : #7 (synthèse de #2, #3, #4, #5, #50, #51)

## Contexte
App Linker doit rester quasi invisible au repos (CPU ≈ 0, RAM < 10 Mo visés), offrir une UI Windows 11 haut de gamme et un code bien factorisé, sans droits administrateur.

## Décisions

### 1. Deux processus (`docs/bench/stack.md`)
| Processus | Rôle | Techno |
|---|---|---|
| `applinker.exe` (résident) | surveillance, moteur de règles, lancement/fermeture, tray natif, autostart, IPC serveur | Rust + crate `windows`, **sans runtime async**, sans WebView |
| `applinker-ui.exe` (à la demande) | fenêtre de configuration ; quitte à la fermeture | Tauri 2 + Svelte 5 + TypeScript, composants maison sur `tokens.json` |

### 2. Détection (`docs/bench/process-monitor.md`)
Shell hook `HSHELL_WINDOWCREATED` + attente noyau sur handle + snapshot Toolhelp pour la réconciliation et, si nécessaire, filet de sécurité à 60 s.

### 3. Moteur pur et boucle unique
`RuleEngine::handle(event, now) -> Vec<Command>` : fonction pure et déterministe, horloge injectée. Une seule boucle de messages Win32 (thread principal) reçoit les événements (hook, attentes via `PostMessage`, IPC, tray, timers) et exécute les commandes. Aucun verrou partagé.

### 4. Installation et mise à jour (`docs/bench/update.md`)
Velopack + signature ed25519 (en attente des clés, #35). Configuration dans `%LOCALAPPDATA%\AppLinker\config\`.
*Précision (#34)* : binaires installés dans `%LOCALAPPDATA%\AppLinker.App\` (identifiant de paquet `AppLinker.App`), **séparés des données** (`%LOCALAPPDATA%\AppLinker\`) : la désinstallation Velopack efface tout le dossier de l'app, la configuration doit pouvoir survivre. Démarrage avec Windows vers `AppLinker.App\current\applinker.exe`, chemin stable entre versions. Étapes d'installation traitées par le résident sans le SDK Velopack (`vpk pack --skipVeloAppCheck`).

### 5. IPC
Pipe nommé `\\.\pipe\AppLinker-<SID>`, ACL limitée à l'utilisateur, messages JSON préfixés par leur longueur, champ `protocol` versionné (règles R-I1/R-I2).

### 6. Structure du dépôt
```
Cargo.toml                 workspace, profil release optimisé
crates/
  core/      applinker-core      modèle + RuleEngine (pur ; dépend seulement de serde pour les dérivations)
  config/    applinker-config    lecture/écriture atomique, validation, migrations
  ipc/       applinker-ipc       protocole résident ⇄ UI
  log/       applinker-log       journal fichier borné et rotatif
  platform/  applinker-platform  adaptateurs Windows (cfg(windows)) : monitor, controller, autostart, power, apps, tray
  daemon/    applinker           binaire résident : composition, boucle d'événements
ui/                              applinker-ui (Tauri 2 + Svelte 5), à partir de V0.4
docs/  .claude/  .github/
```

### 7. Dépendances autorisées
`serde`, `serde_json` (config/IPC), `windows` (features au plus juste), `log` (façade). Toute autre dépendance du résident doit être justifiée dans sa PR (taille, RAM, maintenance). Pas de `tokio`, `async-std`, `chrono` (dates via `std::time` + `GetSystemTime`), ni de crate de tray tierce dans le résident.

### 8. Qualité
Rust stable, édition 2024. `cargo fmt`, `clippy -D warnings` (cibles Linux et `x86_64-pc-windows-msvc`), tests du cœur sur Linux et Windows en CI, intégration Win32 sur `windows-latest`. `unsafe` confiné à `platform`, chaque bloc commenté (`// SAFETY:`).

## Conséquences
- ➕ Coût au repos minimal, UI libre de ses choix, cœur testable partout.
- ➖ Deux binaires et un protocole à versionner ; le menu du tray reste natif et minimal.
- ➖ Les mesures réelles (#38) peuvent remettre en cause des ordres de grandeur ; la structure, elle, reste valable.
- Docs alignées : `architecture.md`, `codegraph.md`, `CLAUDE.md`.
