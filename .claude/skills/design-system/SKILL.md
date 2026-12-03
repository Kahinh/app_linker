---
name: design-system
description: Direction artistique et design system d'App Linker - principes, tokens (couleurs, typo, espacements, rayons, motion), composants, règles UX et accessibilité. À charger pour toute maquette, tout écran, composant, texte d'interface, icône tray ou notification.
---

# Design system App Linker

Référence complète : `docs/design/direction-artistique.md`. Valeurs : **`docs/design/tokens.json`** (source unique). Vocabulaire : `docs/design/glossaire.md` (skill `ux-writing`). Maquettes : skill `design-mockup`. Ce skill en est la version opérationnelle.

## Principes
1. **Retenue** — chaque élément doit mériter sa place. Une action principale par écran.
2. **Natif Windows 11** — Fluent 2, Mica, coins arrondis, Segoe UI Variable, icônes Fluent System Icons. L'app doit sembler faite par Microsoft, en mieux.
3. **Clarté du modèle** — le mode d'un dossier se comprend d'un coup d'œil : Groupe = ⇄, Principal = →.
4. **Calme** — pas de notifications sauf erreur ou mise à jour ; l'état se lit dans le tray.
5. **Accessible par défaut** — clavier, Narrateur, contraste AA, contraste élevé, mouvement réduit.

## Tokens (noms canoniques — ne jamais coder une valeur en dur)

| Catégorie | Tokens |
|---|---|
| Couleurs | `bg/base` (Mica ou repli), `bg/layer`, `bg/layer-alt`, `bg/subtle-hover`, `fg/primary`, `fg/secondary`, `fg/disabled`, `stroke/card`, `stroke/divider`, `accent/default` (= accent système), `accent/fg`, `status/success`, `status/warning`, `status/critical` — chacun en clair **et** sombre |
| Typo | `type/caption` 12/16, `type/body` 14/20, `type/body-strong` 14/20 600, `type/subtitle` 20/28 600, `type/title` 28/36 600 — Segoe UI Variable (Text / Display) |
| Espacement | grille de 4 : `space/1`=4, `2`=8, `3`=12, `4`=16, `6`=24, `8`=32, `12`=48 |
| Rayons | `radius/control`=4, `radius/card`=8, `radius/window`=8 |
| Élévation | `shadow/card`, `shadow/flyout`, `shadow/dialog` |
| Motion | `motion/fast`=100 ms, `motion/normal`=167 ms, `motion/slow`=250 ms ; easing `decelerate` (entrée), `accelerate` (sortie) ; désactivé si mouvement réduit |

## Structure de l'app
- Fenêtre unique ~ 960×640, redimensionnable, barre de titre intégrée (Mica).
- **Navigation latérale** : liste des dossiers (icône empilée des apps, nom, pastille d'état) + « Nouveau dossier » + « Paramètres » en bas.
- **Détail dossier** : en-tête (nom éditable inline, sélecteur de mode segmenté Groupe ⇄ / Principal →, interrupteur actif), liste des apps en cartes (icône exe, nom produit, chemin en `fg/secondary`, badge « Principale », menu …), zone d'ajout (bouton + glisser-déposer).
- **État vide** : illustration minimale + une phrase + une action.
- **Tray** : icône monochrome adaptée au thème de la barre des tâches ; variantes actif / suspendu / erreur ; menu court.

## Interactions signature
- **État vivant** : chaque carte d'app affiche une pastille `status-running` quand l'app tourne, « ouverte par App Linker » en `fg-secondary`. Le dossier actif pulse une fois (≤ 250 ms) à chaque déclenchement, jamais en boucle.
- **Annuler plutôt que confirmer** : suppression/retrait → InfoBar « Annuler » 8 s, pas de boîte de dialogue.
- **Édition inline** : renommer un dossier en cliquant sur son titre ; Entrée valide, Échap annule.
- **Glisser-déposer partout** : exe, `.lnk`, `.url` sur la fenêtre ou sur un dossier de la navigation.
- **Choisir une app sans l'Explorateur** : sélecteur d'apps installées, recherche instantanée (nom + éditeur, sans accents), liste A→Z au clavier, « Parcourir un fichier » seulement en recours (#68).
- **Diagnostic en un clic** : une app en erreur affiche la raison et l'action (« Localiser », « Réessayer »).
- **Raccourcis** : `Ctrl+N` nouveau dossier, `Ctrl+F` recherche, `F2` renommer, `Suppr` retirer, `Ctrl+,` paramètres, `Échap` fermer la fenêtre.

## Composants
Bouton (accent, standard, subtil), interrupteur, sélecteur segmenté, champ texte, carte d'app, liste réordonnable, menu contextuel, boîte de dialogue, InfoBar, toast, info-bulle. Chaque composant : états repos / survol / pressé / focus / désactivé / erreur, clair & sombre.

## Micro-textes
- Tutoiement non, vouvoiement léger ; phrases courtes ; verbes d'action sur les boutons (« Ajouter une app », pas « OK »).
- Erreurs : ce qui s'est passé + quoi faire. Ex. « Impossible de lancer Map Traveller : fichier introuvable. Mettez à jour son emplacement. »
- FR et EN maintenus ensemble.

## Checklist de revue UI
- [ ] Uniquement des tokens ; aucune couleur/taille en dur.
- [ ] Clair, sombre, contraste élevé vérifiés.
- [ ] Tout faisable au clavier, ordre de focus logique, focus visible.
- [ ] Noms accessibles sur icônes et boutons.
- [ ] États vide/erreur/chargement conçus.
- [ ] Animations ≤ 250 ms, désactivées en mouvement réduit.
- [ ] Pas de coût au repos (UI détruite à la fermeture).
