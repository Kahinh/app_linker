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
1. Lister les modules et leurs imports :
   - Rust : `cargo modules structure` / `cargo modules dependencies --no-externs` (crate `cargo-modules`), ou `grep -rn "^use crate::" src/`.
   - Front (si Tauri) : `npx madge --json src/` ou `grep -rn "from '\.\./" src/`.
2. Comparer au tableau « Dépendances autorisées » de `docs/codegraph.md`.
3. Mettre à jour le diagramme Mermaid **cible** si l'architecture change (et l'ADR si c'est structurant), puis la section « Graphe réel » (généré).
4. Signaler toute arête interdite comme bloquante, avec la correction (inverser via un trait/événement, déplacer la logique).

## Règles d'or
- `domain` (RuleEngine + modèle) ne dépend de **rien** d'autre que la bibliothèque standard.
- Les adaptateurs (`platform/*`) dépendent du domaine, jamais l'inverse.
- `app` (composition root) est le seul endroit qui connaît tout le monde.
- L'UI ne parle qu'à l'API de commandes/événements de `app`, jamais directement à `platform`.
- Pas de dépendance circulaire.

## Outillage optionnel
Un serveur MCP de type « code graph » (indexation symboles/appels) peut être ajouté dans `.mcp.json` une fois le code présent ; le choix est à faire dans l'ADR outillage. En attendant, ce skill + les commandes ci-dessus suffisent.
