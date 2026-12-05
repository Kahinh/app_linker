---
name: design-system
description: Direction artistique et design system d'App Linker - principes, tokens (couleurs, typo, espacements, rayons, motion), composants, règles UX et accessibilité. À charger pour toute maquette, tout écran, composant, texte d'interface, icône tray ou notification.
---

# Design system App Linker

Référence complète : `docs/design/direction-artistique.md`. Valeurs : **`docs/design/tokens.json`** (source unique). Vocabulaire : `docs/design/glossaire.md` (skill `ux-writing`). Maquettes : skill `design-mockup`. Ce skill en est la version opérationnelle.

## Principes
1. **Retenue** — chaque élément doit mériter sa place. Une action principale par écran.
2. **Console dense** — surfaces opaques, bordures fines, états très lisibles, rail d'icônes ; polices et accent du système (Segoe UI Variable, Cascadia Mono), icônes Fluent System Icons. Direction « console » (#168).
3. **Clarté du modèle** — le mode d'un dossier se comprend d'un coup d'œil : Groupe = ⇄, Principal = →.
4. **Calme** — pas de notifications sauf erreur ou mise à jour ; l'état se lit dans le tray.
5. **Accessible par défaut** — clavier, Narrateur, contraste AA, contraste élevé, mouvement réduit.

## Tokens (noms canoniques — ne jamais coder une valeur en dur)

| Catégorie | Tokens |
|---|---|
| Couleurs | `bg/base`, `bg/rail`, `bg/panel`, `bg/layer` (cartes, listes), `bg/layer-alt` (dialogues), `bg/selected`, `bg/well` (creux), `bg/subtle-hover`, `fg/primary`, `fg/secondary`, `fg/disabled`, `stroke/card`, `stroke/divider`, `accent/default` (= accent système), `accent/fg`, `status/success`, `status/warning`, `status/critical`, `status/running` (+ `status/running-bg`) — chacun en clair **et** sombre |
| Typo | `type/caption` 12/16, `type/body` 13/20, `type/body-strong` 13/20 600, `type/subtitle` 16/24 600, `type/title` 20/28 600 — Segoe UI Variable ; `font/mono` (Cascadia Mono) pour chemins et adresses |
| Espacement | grille de 4 : `space/1`=4, `2`=8, `3`=12, `4`=16, `6`=24, `8`=32, `12`=48 |
| Rayons | `radius/control`=6, `radius/card`=8, `radius/window`=8 |
| Élévation | `shadow/card`, `shadow/flyout`, `shadow/dialog` |
| Motion | `motion/fast`=100 ms, `motion/normal`=167 ms, `motion/slow`=250 ms ; easing `decelerate` (entrée), `accelerate` (sortie) ; désactivé si mouvement réduit |

## Structure de l'app
- Fenêtre unique ~ 960×640, redimensionnable, fond opaque.
- **Rail** (56 px) : Dossiers, Activité, Paramètres ; pastille d'état du résident en bas.
- **Liste des dossiers** (page Dossiers seulement) : titre + « Nouveau dossier » (+), profil, puis les dossiers (pile d'icônes, nom, mode, pastille).
- **Détail dossier** : en-tête (nom éditable inline, étiquette d'état « Ouvert · 2 en cours » / « Fermé », actions d'ordre et de suppression ; puis mode segmenté, interrupteur, « Ouvrir / Fermer le dossier » en accent). Une seule liste « Apps et liens » : app principale (étiquette « Principale »), apps, puis liens web (étiquette « Lien web », icône du navigateur) ; « Choisir une app » et « Ajouter un lien » en tête de liste. Options (fermeture, déclenchement, fenêtres) en colonne à droite.
- **Fenêtres** : carte des écrans avec les fenêtres placées (icône de l'app), liste des fenêtres, capture, premier plan.
- **État vide** : illustration minimale + une phrase + une action.
- **Tray** : icône monochrome adaptée au thème de la barre des tâches ; variantes actif / suspendu / erreur ; menu court au clic droit.
- **Mini-menu** (#174, clic gauche) : dessiné en GDI par le résident (`platform::windows::flyout`), donc sans WebView. Couleurs issues des mêmes tokens via `crates/platform/src/palette.rs` (généré par `tools/tokens.js`, translucides pré-mélangées sur `bg-layer`) ; accent système ; thème des apps. 360 px : en-tête (logo, état, pause), bandeau si suspendu ou en erreur, « Dossiers » + profil, jusqu'à 8 lignes (pile d'icônes, nom, badge « manuel », pastille d'état, raccourci, Ouvrir en accent / Fermer), pied « Ouvrir App Linker ». Détruit à la perte du focus ; clavier : Tab/flèches, Entrée, Échap. Mise en page pure dans `platform::flyout`.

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
