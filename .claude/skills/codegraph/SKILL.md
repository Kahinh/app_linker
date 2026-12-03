---
name: codegraph
description: Maintient docs/codegraph.md, le graphe des modules d'App Linker et les règles de dépendances autorisées. À utiliser quand on ajoute, renomme, supprime un module ou une dépendance entre modules, et en revue pour détecter une dépendance interdite.
---

# Codegraph

`docs/codegraph.md` est la carte du code : modules, responsabilités, dépendances autorisées, et (une fois le code présent) graphe réel généré.

## Quand l'utiliser
- Nouveau module, fichier racine de module, ou dépendance inter-module → mettre à jour le graphe dans la même PR.
- Revue : vérifier que le diff n'introduit aucune arête interdite.

## Procédure
1. `python3 tools/codegraph.py` : régénère la table « Graphe réel » de `docs/codegraph.md` depuis `cargo metadata` et signale toute arête interdite. La CI lance `--check`, qui échoue sur une arête interdite ou une table périmée.
2. Nouveau crate ou nouvelle arête autorisée : mettre à jour **à la fois** le tableau « Dépendances autorisées » de `docs/codegraph.md` et `ALLOWED` dans `tools/codegraph.py`, ainsi que le diagramme cible (et l'ADR si c'est structurant).
3. Nouveau module : ajouter sa ligne dans la section « Modules » (rôle en une phrase).
4. Dépendances internes à un crate : `grep -rn "^use crate::" crates/<crate>/src/`.
5. Signaler toute arête interdite comme bloquante, avec la correction (inverser via un trait/événement, déplacer la logique).

## Règles d'or
- `core` (modèle, validation, puis RuleEngine) ne dépend que de `serde` : aucune I/O, horloge injectée.
- `platform` (adaptateurs Windows, seul code `unsafe`) dépend de `core`, jamais l'inverse ; ses types purs (`shell`, `icons`, `autostart`) sont testables sous Linux.
- `daemon` (`applinker.exe`, racine de composition) est le seul à connaître tous les crates.
- L'UI (`ui/`, V0.4) ne parle au résident que par `ipc`.
- Pas de dépendance circulaire.

## Outillage
Serveur MCP d'indexation du code : évalué en V0.1 (#55), inutile sous ~5 000 lignes (≈ 2 500 aujourd'hui) ; à réévaluer au-delà.
