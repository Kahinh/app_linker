---
name: adr
description: Rédiger une Architecture Decision Record pour App Linker - quand en écrire une, format, mesures exigées, mise à jour des docs liées. À utiliser pour toute décision structurante (stack, mécanisme de détection, mise à jour, nouvelle dépendance majeure, changement du modèle métier).
---

# ADR

## Quand
Décision coûteuse à défaire : stack, bibliothèque majeure, mécanisme système (détection, autostart, updater), format de config, frontière de module, sémantique métier.

## Procédure
1. Numéro suivant dans `docs/adr/` (`0001`, `0002`…), copier `0000-template.md` → `NNNN-titre-court.md`.
2. Au moins **deux options réelles** comparées, avec mesures quand la sobriété est en jeu (skill `perf-budget`) — pas d'opinion sans chiffres.
3. Statut `proposé` → validation explicite de l'utilisateur → `accepté`.
4. Mettre à jour dans la même PR : `docs/architecture.md`, `docs/codegraph.md`, `CLAUDE.md` (commandes, stack), skills concernés.
5. Une ADR acceptée n'est jamais réécrite : on la remplace par une nouvelle (`remplacé par NNNN`).

## Qualité
Contexte compréhensible par quelqu'un qui arrive dans six mois ; conséquences négatives assumées et listées.
