# CLAUDE.md — App Linker

Utilitaire Windows 10/11 qui synchronise le cycle de vie d'applications : quand une app démarre, d'autres démarrent (et se ferment ensuite), selon des **dossiers** et des **modes**. Il tourne en permanence dans la zone de notification : **il doit être quasi invisible en ressources**.

> Statut : **V0.6 livrée** (V0.5 livrée, mise à jour automatique comprise : [ADR 0002](docs/adr/0002-mise-a-jour.md)), **V1.0 en cours** (reste : validation manuelle #42, publication #44). Architecture : [ADR 0001](docs/adr/0001-architecture.md) — résident Rust natif `applinker.exe` + interface Tauri 2 / Svelte 5 `applinker-ui.exe` lancée à la demande.

## Les trois piliers (non négociables)

1. **Sobriété extrême** — CPU ≈ 0 % au repos (< 0,1 % moyen sur 10 min), RAM privée cumulée < 20 Mo (idéal < 10 Mo), zéro activité disque/réseau périodique, zéro boucle active, UI détruite (pas masquée) à la fermeture. Voir skill `perf-budget`.
2. **UI/UX irréprochable** — sobre, dense et lisible (direction « console », #168), clair & sombre, accessible. Voir skills `design-system`, `ux-writing`, `design-mockup` ; valeurs dans `docs/design/tokens.json`.
3. **Code bien factorisé** — modules à responsabilité unique, frontières nettes (`docs/codegraph.md`), logique métier pure et testable, aucune duplication, aucune abstraction spéculative.

En cas de conflit : sécurité des processus de l'utilisateur > sobriété > UX > vitesse de livraison.

## Modèle métier (résumé — source de vérité : skill `domain-model`)

- **App** : *cible de lancement* (exe/args/répertoire, URI ou app Store) + *signature de détection* (processus à surveiller — souvent différent pour les launchers). Définie une fois, référencée par N dossiers.
- **Dossier** : ensemble d'apps + un mode + options (actif, lancement auto, fermeture auto, délai).
- **Mode 1 — Groupe** : l'ouverture par l'utilisateur de n'importe quelle app du dossier lance les autres.
- **Mode 2 — Principal** : l'app principale lance les autres ; l'inverse jamais.
- **Lien web** (#46, #47) : URL ouverte après les apps, une fois par activation, dans le navigateur choisi (une fenêtre par navigateur) ; cible uniquement, jamais déclencheur ni fermé.
- **Placement** (#69, #160) : écran, zone et état par fenêtre, appliqués une fois par activation voulue par l'utilisateur ; jamais la fenêtre du déclencheur ; app au premier plan à la fin.
- **Profils** (#159) : jeux indépendants d'apps et de dossiers, un seul actif (son contenu à la racine de la config) ; changer de profil ne lance ni ne ferme rien.
- Règles clés : seules les apps lancées par l'utilisateur déclenchent ; pas de cascade par défaut (cascade opt-in par dossier, sans cycle, #66) ; comptage de références entre dossiers ; on ne ferme **que** ce qu'App Linker a lancé, après vérification PID + date de création + chemin.

## Architecture (cible)

Modules : `ProcessMonitor` → `RuleEngine` → `ProcessController`, avec `ConfigStore`, `Updater`, `Tray`, `UI`, `Logging`. Le `RuleEngine` est **pur** (aucun appel système, horloge injectée) et consomme une file d'événements unique et sérialisée. Graphe, règles de dépendances et correspondance modules → crates (`core`, `config`, `ipc`, `log`, `platform`, `daemon`) : `docs/codegraph.md`. Vue d'ensemble : `docs/architecture.md`.

## Feuille de route

Milestones `V0` → `V0.6` → `V1.0` → `Future`. Epic : #1. Détail : `docs/roadmap.md`. Chaque version a une issue de suivi ; chaque tâche est une sous-issue.

## Workflow

- Démarrer / clôturer une version → skill `version-kickoff`.

- Toujours partir d'une issue. Branche `feat/<n°>-<slug>` ou `fix/<n°>-<slug>`. PR qui référence l'issue (`Closes #n`) et remplit le template.
- Feature non triviale → skill `feature-workflow` (architect → implémentation → code-reviewer + perf-auditor + ux-designer si UI).
- Décision structurante → ADR dans `docs/adr/` (modèle `0000-template.md`).
- Toute modification de module/dépendance → mettre à jour `docs/codegraph.md` (skill `codegraph`).
- Préparer/organiser des issues → skill `github-issues` (milestones + sous-issues via `gh api`).

## Conventions de code

- Pas de nouvelle dépendance sans justification (taille, RAM, maintenance) dans la PR.
- Pas de `unwrap()`/panic en code de production ; erreurs typées, remontées et journalisées.
- Pas de timer périodique sans justification chiffrée ; préférer événements et handles d'attente.
- Fonctions courtes, noms explicites, pas de commentaire qui paraphrase le code ; commenter le *pourquoi*.
- Tests : RuleEngine couvert par scénarios (horloge et processus simulés) ; intégration Win32 sur runner Windows.
- Langue : code et identifiants en anglais ; docs, issues et UI en français (UI localisée FR/EN).

## Commandes

```bash
cargo fmt --all --check                                   # format
cargo clippy --workspace --all-targets -- -D warnings     # lint (Linux)
cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings   # lint du code Windows
cargo test --workspace                                    # tests (cœur testable sur Linux)
cargo build --release -p applinker                        # binaire résident (sur Windows)
cargo deny --locked check                                 # licences, doublons, sources des dépendances
npx -y jscpd@5.4.3 --config .jscpd.json                   # duplication (≤ 2 %)
python3 tools/codegraph.py [--check]                      # graphe réel des crates → docs/codegraph.md
node tools/render-tray-icons.js                           # icônes tray PNG depuis docs/design/icons
node tools/render-app-icon.js                             # icône de l'app (interface, installateur, applinker.exe)
node tools/screenshots.js                                 # captures de la doc (docs/images), après le build de ui
node tools/tokens.js [--check]                            # ui/src/lib/tokens.css et crates/platform/src/palette.rs depuis docs/design/tokens.json
(cd ui && npm ci && npm run check && npm test && npm run build)   # interface : types, tests, build
(cd ui/src-tauri && cargo clippy --target x86_64-pc-windows-msvc -- -D warnings)   # interface côté Rust
pwsh tools/measure-idle.ps1 -Exe target/release/applinker.exe   # mesure au repos (Windows)
pwsh tools/bench-flyout.ps1 -Exe target/release/applinker.exe -FakeApp target/release/examples/fakeapp.exe   # mini-menu : délai, fuites GDI/USER (Windows)
python3 tools/changelog.py prepare X.Y.Z                 # préparer une version (versions + CHANGELOG), puis PR et tag vX.Y.Z
pwsh tools/package.ps1 -Version X.Y.Z                    # installateur Velopack (Windows) ; tools/test-install.ps1 l'éprouve
```
Le code Windows (`crates/platform`, `crates/daemon`) se vérifie ici avec la cible `x86_64-pc-windows-msvc` ; il se teste réellement en CI sur `windows-latest`. Seuils de qualité : `CONTRIBUTING.md` › Garde-fous de la CI.

Hooks Claude Code fournis (à activer dans `.claude/settings.json` ou `settings.local.json`, voir `.claude/hooks/README.md`) : `format.sh` (rustfmt du fichier édité) et `lint.sh` (clippy strict avant de rendre la main si du Rust a changé).

## Agents et skills disponibles

| Agent (`.claude/agents/`) | Rôle |
|---|---|
| `architect` | Conception, découpage, ADR, frontières de modules |
| `perf-auditor` | Revue sobriété CPU/RAM/IO, budgets |
| `ux-designer` | DA, design system, parcours, accessibilité |
| `win32-specialist` | Processus, WMI/ETW, tray, autostart, veille |
| `code-reviewer` | Factorisation, lisibilité, correction, sécurité processus |
| `test-engineer` | Scénarios RuleEngine, tests d'intégration, E2E |
| `issue-planner` | Découpage en issues/sous-issues/milestones |
| `security-auditor` | Sûreté des processus, config, URLs, mise à jour signée, CI |

| Skill (`.claude/skills/`) | Usage |
|---|---|
| `domain-model` | Sémantique exacte des dossiers, modes, liens |
| `perf-budget` | Budgets, méthode de mesure, anti-patterns |
| `design-system` | Tokens, composants, règles UX |
| `win32-process` | Patterns Windows sûrs et sobres |
| `codegraph` | Maintenir le graphe des modules |
| `feature-workflow` | Orchestration des subagents pour une feature |
| `github-issues` | Créer issues, milestones, sous-issues |
| `release-update` | Versionnage, release, mise à jour auto |
| `app-compat` | Launchers, apps tray, Store/UWP, protocoles : cas réels |
| `design-mockup` | Maquettes HTML haute fidélité rendues clair/sombre |
| `ux-writing` | Textes d'interface FR/EN, glossaire, ton |
| `adr` | Rédiger une décision d'architecture |
| `version-kickoff` | Démarrer / clôturer une version |
