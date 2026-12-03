---
name: github-issues
description: Créer et organiser les issues GitHub d'App Linker - milestones de version, issues de suivi, sous-issues, labels - via gh api REST. À utiliser pour préparer une version, découper une feature, ou mettre à jour la feuille de route.
---

# Issues GitHub (dépôt `kahinh/app_linker`)

## Organisation
- **Epic** : #1. Ses sous-issues sont les **issues de suivi de version** (label `type: epic`).
- **Milestones** = versions : `V0`, `V0.1` … `V1.0`, `Future`.
- **Tâches** : sous-issues de l'issue de suivi de leur version, même milestone, titre préfixé `[Vx.y]`.
- **Labels** : `area: spec|core|ui|windows|update|perf|infra`, `type: epic`, `status: on hold` (backlog validé, non planifié), + `enhancement|bug|documentation|accessibility`.

## Commandes (REST uniquement)
```bash
R=repos/kahinh/app_linker
gh api "$R/milestones?state=all" --jq '.[] | "\(.number) \(.title)"'
gh api "$R/issues?milestone=<num>&state=all&per_page=100" --jq '.[] | "\(.number) \(.title)"'
# créer
gh api $R/issues -f title='[V0.3] …' -F body=@body.md -f 'labels[]=area: core' -f 'labels[]=enhancement' -F milestone=<num>
# rattacher en sous-issue (sub_issue_id = champ "id", PAS le numéro)
ID=$(gh api $R/issues/<child> --jq .id)
gh api -X POST $R/issues/<parent>/sub_issues -F sub_issue_id=$ID
gh api $R/issues/<parent>/sub_issues --jq '.[].number'
```

## Modèle de corps
```markdown
## Contexte
…
## À faire
- [ ] …
## Critères d'acceptation
- …
```
Les commentaires et corps postés se terminent par le pied « _Généré par Claude Code_ ».

## Après création
- Ajouter `- [ ] #<n>` à la section « Tâches » de l'issue de suivi.
- Mettre à jour `docs/roadmap.md` si une version change.
- Ne jamais créer en masse sans validation de l'utilisateur sur le découpage.
