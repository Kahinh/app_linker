---
name: feature-workflow
description: Orchestration de bout en bout d'une issue App Linker avec les subagents - cadrage, plan d'architecte, implémentation, tests, revues parallèles (code, perf, UX, Win32), PR. À utiliser quand l'utilisateur demande d'implémenter une issue ou une feature non triviale.
---

# Workflow feature

Entrée : un numéro d'issue. Si absent, demander ou utiliser l'agent `issue-planner` pour en créer une.

## 1. Cadrage
- Lire l'issue et son issue parente (`gh api repos/kahinh/app_linker/issues/<n>`), la milestone, les dépendances.
- Vérifier que les prérequis (issues antérieures de la version) sont fermés ; sinon le signaler.
- Créer la branche `feat/<n>-<slug>`.

## 2. Plan
- Agent **`architect`** → plan (modules, interfaces, impact codegraph, coût ressources, tests).
- Si la feature touche l'API Windows : agent **`win32-specialist`** en parallèle.
- Si elle touche l'UI : agent **`ux-designer`** en parallèle (écrans, états, textes) ; maquette d'abord avec `design-mockup` si l'écran n'existe pas encore, textes avec `ux-writing`.
- Si elle touche détection/lancement/fermeture : charger `app-compat`.
- Si elle impose une décision structurante : ADR via le skill `adr`.
- Synthétiser, trancher les divergences, présenter le plan à l'utilisateur si le choix est structurant.

## 3. Implémentation
- Tests d'abord pour le RuleEngine (agent **`test-engineer`** pour les scénarios).
- Implémenter par petits commits cohérents ; respecter `CLAUDE.md`.
- Mettre à jour `docs/codegraph.md` (skill `codegraph`) et les docs touchées.

## 4. Revue (en parallèle)
- **`code-reviewer`** (toujours), **`perf-auditor`** (toujours pour le code résident), **`ux-designer`** (si UI), **`win32-specialist`** (si Win32), **`security-auditor`** (si ProcessController, ConfigStore, Updater, liens web ou CI de release).
- Corriger les 🔴 et 🟠 ; justifier les suggestions écartées.
- Lint, format, tests verts.

## 5. PR
- PR vers `main` avec le template, `Closes #<n>`, résumé des mesures perf si pertinent.
- Cocher la tâche dans l'issue de suivi de la version.

Ne jamais sauter l'étape 4. Ne jamais désactiver un test pour passer.
