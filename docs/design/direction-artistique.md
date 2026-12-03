# Direction artistique

> Version de travail, à finaliser avec les maquettes de #6. Version opérationnelle : skill `.claude/skills/design-system`.

## Intention
**Sobre, élégant, moderne, dernier cri.** App Linker doit donner l'impression d'un outil natif Windows 11 haut de gamme : silencieux, précis, qui s'efface derrière les apps qu'il orchestre.

Mots-clés : *calme · précis · aéré · natif · tactile*.

## Langage visuel
- **Matière** : fond Mica (repli uni sur Windows 10), cartes en couche légèrement surélevée, séparateurs fins.
- **Couleur** : neutres dominants ; **une seule** couleur d'accent, celle du système de l'utilisateur. Les couleurs d'état (succès, avertissement, erreur) n'apparaissent que lorsqu'il y a un état à signaler.
- **Typographie** : Segoe UI Variable ; hiérarchie à trois niveaux maximum par écran.
- **Iconographie** : Fluent System Icons (style regular, filled pour l'état actif) ; icônes des apps extraites des exécutables, toujours affichées en 32 px nets.
- **Formes** : rayons 4 (contrôles) / 8 (cartes, fenêtre).
- **Mouvement** : transitions de 100 à 250 ms, entrée décélérée ; réorganisation fluide des cartes ; aucune animation décorative en boucle.

## Principes UX
1. **Zéro configuration pour démarrer** : premier lancement → proposer de créer un dossier à partir des apps ouvertes en ce moment (deux clics).
2. **Le tray suffit au quotidien** : ouvrir/fermer un dossier, suspendre, voir ce qui tourne — sans ouvrir la fenêtre.
3. **Toujours expliquer** : chaque action automatique est traçable dans « Activité » (« 14:02 — Dofus ouvert → Map Traveller lancé »). Une app qui n'a pas démarré dit pourquoi.
4. **Réversible** : annuler plutôt que confirmer.
5. **Silencieux** : aucune notification si tout va bien ; jamais de vol de focus lors d'un lancement automatique.
6. **Rapide** : fenêtre affichée en < 500 ms, toute action en un clic ou un raccourci.

## Signature d'App Linker
- **Le lien** comme motif : deux formes reliées. Logo et icône tray dérivés de ce motif, monochromes.
- **Les modes rendus visibles** : Groupe = apps reliées en anneau (⇄) ; Principal = une app en tête, les autres en éventail (→). Ce visuel apparaît dans le sélecteur de mode et en filigrane de l'en-tête du dossier.
- **Pile d'icônes** : chaque dossier est représenté dans la navigation par les icônes empilées de ses apps.

## Écrans à maquetter (#6)
Liste et statut : [`mockups/README.md`](mockups/README.md). Tokens : [`tokens.json`](tokens.json). Vocabulaire : [`glossaire.md`](glossaire.md).

## Références
- Fluent 2 Design System — https://fluent2.microsoft.design/
- Windows app design — https://learn.microsoft.com/windows/apps/design/
- Paramètres de Windows 11, PowerToys, Microsoft Store : niveau de finition visé.
