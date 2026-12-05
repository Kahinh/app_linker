# Direction artistique

> Direction « console » (#168), qui remplace la première direction Fluent / Mica. Version opérationnelle : skill `.claude/skills/design-system`.

## Intention
**Sobre, dense, précis.** App Linker se lit comme une console de supervision : on voit d'un coup d'œil ce qui est lié, ce qui tourne et ce qui coince, puis l'outil s'efface derrière les apps qu'il orchestre. Inspiration : les tableaux de bord d'administration réseau (sombres, denses, états lisibles), sans en reprendre ni icônes ni marque.

Mots-clés : *calme · dense · lisible · précis · natif*.

## Langage visuel
- **Structure** : rail d'icônes à gauche (Dossiers, Activité, Paramètres, état du résident), liste des dossiers, puis le contenu. La liste des dossiers n'apparaît que sur la page Dossiers.
- **Matière** : surfaces **opaques** en trois niveaux (fond, panneau, carte), bordures fines de 1 px, ombres quasi absentes. Mica ne sert plus qu'à l'ouverture de la fenêtre, le temps que WebView2 démarre (#142).
- **Couleur** : neutres froids dominants ; **une seule** couleur d'accent, celle du système de l'utilisateur. Les couleurs d'état n'apparaissent que lorsqu'il y a un état à signaler ; « en cours » est une étiquette verte (texte + pastille, jamais la couleur seule).
- **Typographie** : Segoe UI Variable, corps 13 px ; titres de section en petites capitales espacées (`.eyebrow`) ; chemins et adresses en Cascadia Mono (`.mono`). Deux polices système : rien à embarquer.
- **Iconographie** : Fluent System Icons (style regular) ; icônes des apps extraites des exécutables ; un lien web prend l'icône de son navigateur (globe à défaut), sans requête réseau.
- **Listes** : une app ou un lien = une ligne d'une même liste (icône, nom, étiquettes, chemin, actions), séparée par un filet. Les apps d'abord (la principale en tête), puis les liens web.
- **Formes** : rayons 6 (contrôles) / 8 (cartes, fenêtre) ; étiquettes en pilule.
- **Mouvement** : transitions de 100 à 250 ms, entrée décélérée ; réorganisation fluide des lignes ; aucune animation décorative en boucle.

## Principes UX
1. **Zéro configuration pour démarrer** : premier lancement → proposer de créer un dossier à partir des apps ouvertes en ce moment (deux clics).
2. **Le tray suffit au quotidien** : ouvrir/fermer un dossier, suspendre, voir ce qui tourne — sans ouvrir la fenêtre. Un clic sur l'icône ouvre le mini-menu (#174), dessiné par le résident pour s'afficher instantanément ; le clic droit garde le menu classique.
3. **Toujours expliquer** : chaque action automatique est traçable dans « Activité » (« 14:02 — Dofus ouvert → Map Traveller lancé »). Une app qui n'a pas démarré dit pourquoi.
4. **Réversible** : annuler plutôt que confirmer.
5. **Silencieux** : aucune notification si tout va bien ; jamais de vol de focus lors d'un lancement automatique.
6. **Rapide** : fenêtre affichée en < 500 ms, toute action en un clic ou un raccourci.

## Signature d'App Linker
- **Le lien** comme motif : deux formes reliées. Logo et icône tray dérivés de ce motif, monochromes.
- **Les modes rendus visibles** : Groupe = apps reliées en anneau (⇄) ; Principal = une app en tête, les autres en éventail (→). Ce visuel apparaît dans le sélecteur de mode et en filigrane de l'en-tête du dossier.
- **Pile d'icônes** : chaque dossier est représenté dans la navigation par les icônes empilées de ses apps.
- **Carte des écrans** : les fenêtres placées d'un dossier se voient à leur place, écran par écran, et s'éditent d'un clic.

## Écrans à maquetter (#6)
Liste et statut : [`mockups/README.md`](mockups/README.md). Tokens : [`tokens.json`](tokens.json). Vocabulaire : [`glossaire.md`](glossaire.md).

## Références
- Maquettes de la direction « console » : canevas « App Linker — maquettes style tableau de bord » (Claude), écrans Dossier (clair, sombre) et Fenêtres d'un groupe.
- Fluent 2 Design System — https://fluent2.microsoft.design/ (contrôles, accessibilité)
- Windows app design — https://learn.microsoft.com/windows/apps/design/
- Paramètres de Windows 11, PowerToys, Microsoft Store : niveau de finition visé.
