---
name: design-mockup
description: Produire des maquettes haute fidélité d'App Linker en HTML/CSS statique à partir des tokens du design system, les rendre en clair et en sombre avec Playwright et les relire. À utiliser pour la direction artistique (issue 6), pour toute nouvelle vue ou pour comparer des variantes d'UI avant implémentation.
---

# Maquettes HTML

Les maquettes sont des **documents de design**, pas du code de production. Elles vivent dans `docs/design/mockups/`.

## Règles
- Une page HTML autonome par écran : `NN-nom-ecran.html` (ex. `02-dossier-detail.html`).
- Couleurs, typo, espacements, rayons, motion **uniquement** via les variables CSS générées depuis `docs/design/tokens.json` (copier le bloc `:root` / `[data-theme=dark]` en tête du fichier).
- Police : `"Segoe UI Variable", "Segoe UI", system-ui, sans-serif`. Icônes : Fluent System Icons (SVG inline).
- Fenêtre simulée 960×640 avec barre de titre intégrée ; fond opaque de la direction « console » (rail, panneau, cartes).
- Contenu réaliste (vraies apps : jeu + outil compagnon, Spotify, Discord, VS Code…), jamais de « Lorem ipsum ».
- Représenter les états : vide, normal, app en cours (pastille), erreur (chemin introuvable), survol/focus sur au moins un élément.
- Pas de JavaScript sauf pour basculer le thème.

## Rendu et relecture
```bash
node -e "
const {chromium}=require('playwright');(async()=>{const b=await chromium.launch();
for (const t of ['light','dark']){const p=await b.newPage({viewport:{width:1040,height:720},deviceScaleFactor:2,colorScheme:t});
await p.goto('file://'+process.cwd()+'/docs/design/mockups/'+process.argv[1]);
await p.screenshot({path:'docs/design/mockups/png/'+process.argv[1].replace('.html','')+'-'+t+'.png'});}
await b.close();})()" 02-dossier-detail.html
```
Puis : relire chaque PNG avec l'agent `ux-designer` (checklist du skill `design-system`), itérer, et proposer **2 variantes** quand un choix de design est ouvert.

## Livraison
Lister les écrans et PNG dans `docs/design/mockups/README.md`, avec les décisions prises et les questions ouvertes. Les maquettes validées deviennent la référence des issues V0.4.
