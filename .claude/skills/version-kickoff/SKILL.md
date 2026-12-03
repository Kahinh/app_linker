---
name: version-kickoff
description: Démarrer ou clôturer une version de la feuille de route App Linker (V0, V0.1…) - vérifier les prérequis, ordonner les tâches, préparer le plan, puis en fin de version valider la définition de terminé, les budgets et les notes de version. À utiliser quand l'utilisateur dit « on commence la V0.x » ou « on clôture la V0.x ».
---

# Démarrage et clôture de version

## Démarrage
1. Lire l'issue de suivi de la version (`docs/roadmap.md` donne le numéro) et toutes ses sous-issues.
2. Vérifier que la version précédente est close ; lister ce qui reste ouvert et demander s'il faut le reporter.
3. Ordonner les tâches par dépendances (graphe court) ; identifier ce qui peut avancer en parallèle.
4. Vérifier que les skills/agents nécessaires sont à jour (ex. `CLAUDE.md` › Commandes après l'ADR).
5. Proposer l'ordre d'exécution à l'utilisateur, puis enchaîner les issues avec `feature-workflow`.

## Clôture
1. Toutes les sous-issues fermées ou explicitement reportées (déplacées vers la version suivante, sous-issue mise à jour).
2. Définition de terminé de l'issue de suivi vérifiée point par point.
3. Budgets `perf-budget` mesurés si du code résident a changé ; résultats dans l'issue de suivi.
4. Docs à jour : `docs/roadmap.md`, `docs/codegraph.md` (graphe réel), `CLAUDE.md`.
5. Rétrospective courte en commentaire : ce qui a ralenti, quel skill/agent améliorer → issues si besoin.
6. Fermer l'issue de suivi et la milestone ; tag de préversion si applicable (`release-update`).
