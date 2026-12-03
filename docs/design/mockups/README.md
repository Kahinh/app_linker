# Maquettes

Maquettes HTML haute fidélité produites avec le skill `design-mockup` (#6). Rendus PNG clair/sombre dans `png/`.

**Canevas de validation du modèle (v1, déc. 2026)** : https://claude.ai/artifact/Q4LisFGKwfQmwVWdEDSK3o (privé, à partager depuis le menu Partager). Écrans : dossier en mode App principale (clair), dossier en mode Groupe (sombre), création d'un dossier (interactive), menu de la zone de notification, activité et diagnostic, choix d'une app parmi les apps installées (interactive : tapez « ankama »).

| # | Écran | Fichier | Statut |
|---|---|---|---|
| 01 | Premier lancement / état vide | — | à faire |
| 02 | Détail d'un dossier — mode Groupe | canevas v1 | à valider |
| 03 | Détail d'un dossier — mode Principal | canevas v1 | à valider |
| 04 | Création d'un dossier (mode, apps ouvertes, fermeture) | canevas v1 | à valider |
| 05 | Diagnostic d'une app / journal d'activité | canevas v1 | à valider |
| 06 | Paramètres | — | à faire |
| 07 | Menu du tray (états actif, suspendu, erreur) | canevas v1 | à valider |
| 09 | Choisir une app parmi les apps installées (recherche) | canevas v1 | à valider |
| 08 | *(Future)* Lien web dans un dossier | canevas v1 (dans 03) | à valider |

## Décisions (issue #6)
- **Navigation** : barre latérale des dossiers (variante retenue, validée sur le canevas v1) ; la grille de dossiers est écartée car elle cache le détail et oblige à un clic de plus.
- **Sélecteur de mode** : contrôle segmenté avec icône et phrase d'exemple.
- **Identité** : motif « deux anneaux liés ». Icône d'app et icônes de la zone de notification dans [`../icons/`](../icons/) (actif, suspendu, problème ; barre des tâches claire et sombre).
- **Tokens** : [`../tokens.json`](../tokens.json) fait foi ; les maquettes en dérivent.
