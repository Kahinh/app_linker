# App Linker

**Lancez une app, le reste suit.** App Linker est un utilitaire Windows ultra-léger qui démarre (et referme) automatiquement des applications liées entre elles.

> 🚧 **Statut : V0.6 livrée, V1.0 en préparation** — moteur complet (dossiers, modes Groupe et App principale, fermeture sûre), interface de configuration (clair et sombre, FR/EN), installateur par utilisateur sans droits administrateur, rapport de plantage et diagnostic exportable. Sobriété mesurée : 0 % de CPU et ~2 Mo de RAM privée au repos ([banc V0.6](docs/bench/v0.6.md)). Les mises à jour automatiques suivront (#35). Préversion portable : [nightly](https://github.com/Kahinh/app_linker/releases/tag/nightly) ([mode d'emploi](docs/nightly.md)). Suivi : [epic #1](https://github.com/Kahinh/app_linker/issues/1).

## Pourquoi

Certaines applications vont toujours ensemble : un jeu et son outil compagnon, un logiciel de musique et son contrôleur, un IDE et ses outils. App Linker les ouvre pour vous au bon moment et les referme quand vous avez fini, sans que vous ayez à y penser.

## Fonctionnalités prévues

- **Dossiers** : regroupez vos apps ; une même app peut appartenir à plusieurs dossiers.
- **Deux modes par dossier**
  - **Groupe** : ouvrez n'importe quelle app du dossier, les autres s'ouvrent.
  - **Principal** : l'app principale ouvre les autres, mais pas l'inverse.
- **Fermeture intelligente** : quand la dernière app déclencheuse se ferme, App Linker referme proprement ce qu'il a ouvert, et uniquement cela.
- **Multicompte** : plusieurs instances d'une app ? Une seule instance des apps liées.
- **Démarrage avec Windows**, silencieux, dans la zone de notification.
- **Mise à jour automatique** signée, sans droits administrateur.
- **Interface sobre et moderne** (Windows 11, thème clair et sombre).
- *Futur* : **liens web** dans les dossiers (ex. lancer app1 → ouvrir app2 + une page dans le navigateur par défaut).

## Principes

| | Objectif |
|---|---|
| ⚡ Sobriété | CPU ≈ 0 % au repos, RAM < 20 Mo (idéalement < 10 Mo), aucune activité périodique |
| 🎨 UX | Sobre, élégante, accessible, cohérente avec Windows 11 |
| 🧱 Code | Modules à responsabilité unique, logique métier pure et testée |
| 🔒 Sûreté | Ne ferme jamais un processus qu'il n'a pas lancé, aucune élévation, aucune télémétrie |

Ces chiffres sont des objectifs ; ils seront mesurés et publiés (V0.6).

## Feuille de route

| Version | Contenu |
|---|---|
| [V0](https://github.com/Kahinh/app_linker/milestone/1) | Spécification, benchmark des stacks, direction artistique, ADR |
| [V0.1](https://github.com/Kahinh/app_linker/milestone/2) | Tray, instance unique, configuration, démarrage avec Windows |
| [V0.2](https://github.com/Kahinh/app_linker/milestone/3) | Moteur de surveillance, mode Principal |
| [V0.3](https://github.com/Kahinh/app_linker/milestone/4) | Dossiers multiples, mode Groupe |
| [V0.4](https://github.com/Kahinh/app_linker/milestone/5) | Interface de configuration |
| [V0.5](https://github.com/Kahinh/app_linker/milestone/6) | Mise à jour automatique, installateur |
| [V0.6](https://github.com/Kahinh/app_linker/milestone/7) | Performance et fiabilité |
| [V1.0](https://github.com/Kahinh/app_linker/milestone/8) | Première version stable |
| [Future](https://github.com/Kahinh/app_linker/milestone/9) | Liens web dans les dossiers |

Détail : [`docs/roadmap.md`](docs/roadmap.md).

## Documentation

- [`docs/architecture.md`](docs/architecture.md) — architecture cible
- [`docs/codegraph.md`](docs/codegraph.md) — graphe des modules et règles de dépendances
- [`docs/design/direction-artistique.md`](docs/design/direction-artistique.md) — direction artistique
- [`docs/adr/`](docs/adr/) — décisions d'architecture

## Contribuer

Le projet est développé avec l'assistance de [Claude Code](https://claude.com/claude-code). Le contexte projet est dans [`CLAUDE.md`](CLAUDE.md), les subagents dans [`.claude/agents/`](.claude/agents/) et les skills dans [`.claude/skills/`](.claude/skills/).

Toute contribution part d'une issue et passe par une PR utilisant le template du dépôt.
