---
name: release-update
description: Versionnage, publication et mise à jour automatique d'App Linker - SemVer, changelog, pipeline tag vers GitHub Release, signature, manifeste de mise à jour, migrations de config, rollback. À utiliser pour préparer une release ou toucher l'Updater/l'installateur.
---

# Release et mise à jour

## Versions
- SemVer `vMAJOR.MINOR.PATCH`. Avant 1.0 : `v0.<version de roadmap>.<patch>` (ex. V0.3 → `v0.3.x`).
- Changelog « Keep a Changelog » généré depuis les PR (titre = entrée).

## Pipeline (V0.5, #33) — `.github/workflows/release.yml`
1. Préparer : `python3 tools/changelog.py prepare X.Y.Z` (versions alignées dans les 4 manifestes et les lockfiles, section du `CHANGELOG.md` tirée des PR fusionnées depuis le dernier tag) ; relire, PR « Version X.Y.Z », fusion.
2. Tag `vX.Y.Z` sur `main` : `changelog.py check` (tag = versions = section du journal), build propre **sans cache**, tests, budgets (taille, repos), empaquetage Velopack (`tools/package.ps1`), installation/désinstallation réelles (`tools/test-install.ps1`).
3. Signature des artefacts de mise à jour (clé privée en secret GitHub, clé publique embarquée) : **#35, en attente des clés** ; Authenticode : décision #44.
4. GitHub Release (seul job avec droit d'écriture, ne compile rien) : `Setup.exe`, paquet complet `.nupkg`, manifeste Velopack `releases.win.json` (+ `assets.win.json`, `RELEASES`), notes = section du journal. Préversion si la version porte un suffixe (`-beta.1`).
5. Une PR qui modifie la chaîne de release la rejoue à blanc (rien n'est publié).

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
