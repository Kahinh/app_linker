---
name: release-update
description: Versionnage, publication et mise à jour automatique d'App Linker - SemVer, changelog, pipeline tag vers GitHub Release, signature, manifeste de mise à jour, migrations de config, rollback. À utiliser pour préparer une release ou toucher l'Updater/l'installateur.
---

# Release et mise à jour

## Versions
- SemVer `vMAJOR.MINOR.PATCH`. Avant 1.0 : `v0.<version de roadmap>.<patch>` (ex. V0.3 → `v0.3.x`).
- Changelog « Keep a Changelog » généré depuis les PR (titre = entrée).

## Pipeline (V0.5, #33)
1. Tag `vX.Y.Z` sur `main`.
2. CI Windows : build release, tests, budgets perf.
3. Signature des artefacts de mise à jour (clé privée en secret GitHub, clé publique embarquée) ; Authenticode si disponible.
4. GitHub Release : installateur, paquet de mise à jour, manifeste (`latest.json` ou équivalent), notes.

## Updater — règles
- Vérification différée après le démarrage, puis au plus 1 / 24 h. Aucune autre requête réseau.
- Téléchargement en arrière-plan, faible priorité ; **signature vérifiée** avant application.
- Application au prochain démarrage ou sur action utilisateur ; jamais pendant une transition du RuleEngine.
- Ne ferme pas les apps gérées ; l'état est reconstruit par réconciliation.
- Désactivable ; canal `stable` / `beta`.
- Échec → rester sur la version courante, log + InfoBar discrète.

## Config et migrations
- Toute évolution de schéma incrémente `schemaVersion`, avec migration testée N-1 → N ; le fichier d'origine est conservé (`config.json.v{N}.bak`) à la première réécriture, ce qui permet le retour arrière (voir `docs/spec.md`).
- Après mise à jour : chemin de l'entrée autostart vérifié.

## Checklist de release
- [ ] Milestone fermée, critères d'acceptation cochés.
- [ ] Budgets perf respectés (rapport joint).
- [ ] Test de mise à jour depuis la version précédente.
- [ ] Notes de version FR/EN.
