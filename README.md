# App Linker

**Lancez une app, le reste suit.** App Linker est un utilitaire Windows ultra-léger qui démarre (et referme) automatiquement des applications liées entre elles.

> 🚧 **Statut : V0.6 livrée, V1.0 en préparation** — moteur complet (dossiers, modes Groupe et App principale, fermeture sûre), interface de configuration (clair et sombre, FR/EN), installateur par utilisateur sans droits administrateur, rapport de plantage et diagnostic exportable. Sobriété mesurée : 0 % de CPU et ~2 Mo de RAM privée au repos ([banc V0.6](docs/bench/v0.6.md)). Les mises à jour automatiques suivront (#35). Préversion portable : [nightly](https://github.com/Kahinh/app_linker/releases/tag/nightly) ([mode d'emploi](docs/nightly.md)). Suivi : [epic #1](https://github.com/Kahinh/app_linker/issues/1).

## Pourquoi

Certaines applications vont toujours ensemble : un jeu et son outil compagnon, un logiciel de musique et son contrôleur, un IDE et ses outils. App Linker les ouvre pour vous au bon moment et les referme quand vous avez fini, sans que vous ayez à y penser.

<p align="center">
  <img src="docs/images/dossiers-clair.png" width="49%" alt="App Linker, thème clair : un dossier « Dofus » en mode App principale">
  <img src="docs/images/dossiers-sombre.png" width="49%" alt="App Linker, thème sombre">
</p>

## Fonctionnalités

- **Dossiers** : regroupez vos apps ; une même app peut appartenir à plusieurs dossiers.
- **Deux modes par dossier**
  - **Groupe** : ouvrez n'importe quelle app du dossier, les autres s'ouvrent.
  - **App principale** : l'app principale ouvre les autres, mais pas l'inverse.
- **Fermeture intelligente** : quand vous avez fini, App Linker referme proprement ce qu'il a ouvert, et uniquement cela.
- **Multicompte** : plusieurs instances d'une app ? Une seule instance des apps liées.
- **Launchers et Microsoft Store** : lancez Ankama Launcher ou Steam, suivez le jeu.
- **Mini-menu instantané** : un clic sur l'icône de la zone de notification affiche vos dossiers, leur état et un bouton Ouvrir/Fermer chacun, le profil actif et la pause, sans ouvrir la fenêtre (#174).
- **Démarrage avec Windows**, silencieux, dans la zone de notification.
- **Interface sobre et moderne** (Windows 11, clair et sombre, français et anglais, clavier et lecteur d'écran).
- **Diagnostic local** exportable, sans télémétrie.
- **Mise à jour automatique** signée : au démarrage, App Linker installe la nouvelle version s'il y en a une, sans fermer vos apps (#35).
- **Liens web** ouverts avec le dossier, dans le navigateur choisi (#46, #47).

## Installation

Windows 10 (22H2) ou 11, x64. Téléchargez l'installateur (`…-Setup.exe`) depuis les [Releases](https://github.com/Kahinh/app_linker/releases) et lancez-le : installation **pour votre compte, sans droits administrateur**. En attendant la version 1.0 : [préversion portable](docs/nightly.md).

Tout le reste (dossiers, modes, options, désinstallation) : **[guide d'utilisation](docs/guide.md)**.

## Questions fréquentes

**App Linker ferme-t-il mes apps sans prévenir ?** Il ne ferme que ce qu'il a ouvert lui-même, par une demande polie (comme la croix de la fenêtre) : une app peut demander d'enregistrer. Rien n'est forcé, sauf si vous l'autorisez app par app.

**Mon jeu passe par un launcher, ça marche ?** Oui : indiquez dans l'app le *processus à surveiller* (ex. `Dofus.exe`). App Linker lance le launcher et suit le jeu.

**Combien consomme-t-il ?** Rien de visible : 0 % de processeur et environ 2 Mo de mémoire privée au repos, mesurés sur 10 minutes ([banc V0.6](docs/bench/v0.6.md)). La fenêtre de configuration est détruite, pas masquée, quand vous la fermez.

**Windows affiche « Windows a protégé votre ordinateur ».** L'installateur n'est pas encore signé (#44) : **Informations complémentaires** › **Exécuter quand même**.

**Comment signaler un problème ?** Paramètres › **Exporter le diagnostic…**, puis joignez le fichier à une [issue](https://github.com/Kahinh/app_linker/issues).

## Confidentialité

Aucune télémétrie, aucun compte. La seule requête réseau d'App Linker est la recherche de mise à jour, une fois par démarrage, auprès de GitHub ; elle est désactivable dans les Paramètres. Journaux et rapports de plantage restent sur votre ordinateur ; le diagnostic n'est créé que si vous le demandez, et c'est vous qui le transmettez. Aucune élévation, aucune lecture de la mémoire des autres programmes.

## Principes

| | Objectif | Mesuré (V0.6) |
|---|---|---|
| ⚡ Sobriété | CPU ≈ 0 % au repos, RAM < 20 Mo (idéalement < 10 Mo), aucune activité périodique | 0,000 % · 1,9 Mo · aucun réveil |
| 🎨 UX | Sobre, élégante, accessible, cohérente avec Windows 11 | clair et sombre, FR/EN |
| 🧱 Code | Modules à responsabilité unique, logique métier pure et testée | scénarios du moteur, bout en bout sous Windows |
| 🔒 Sûreté | Ne ferme jamais un processus qu'il n'a pas lancé, aucune élévation, aucune télémétrie | [critères d'acceptation](docs/acceptance.md) |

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

- [`docs/guide.md`](docs/guide.md) — guide d'utilisation
- [`docs/architecture.md`](docs/architecture.md) — architecture
- [`docs/codegraph.md`](docs/codegraph.md) — graphe des modules et règles de dépendances
- [`docs/design/direction-artistique.md`](docs/design/direction-artistique.md) — direction artistique
- [`docs/adr/`](docs/adr/) — décisions d'architecture

## Contribuer

Le projet est développé avec l'assistance de [Claude Code](https://claude.com/claude-code). Le contexte projet est dans [`CLAUDE.md`](CLAUDE.md), les subagents dans [`.claude/agents/`](.claude/agents/) et les skills dans [`.claude/skills/`](.claude/skills/).

Toute contribution part d'une issue et passe par une PR utilisant le template du dépôt.

## Licence

[MIT](LICENSE) : réutilisation libre, y compris commerciale, à condition de conserver la mention de copyright et de licence.
