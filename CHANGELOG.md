# Journal des modifications

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) ; versions [SemVer](https://semver.org/lang/fr/).

## [1.0.0-rc.1] — 2026-12-04

Première version publiée, candidate à la V1.0 : à valider sur un vrai poste avant la 1.0.0 (#42).

### Ajouté
- **Dossiers d'apps** : quand une app démarre, les autres démarrent, puis se ferment avec elle. Deux modes : *Groupe* (n'importe quelle app ouvre les autres) et *App principale* (seule la principale ouvre les autres). Apps partagées entre dossiers sans doublon ; App Linker ne ferme que ce qu'il a lui-même ouvert, après vérification de l'identité du processus.
- **Apps réelles** : launchers, apps du Microsoft Store, protocoles (`steam://…`), apps multi-processus ou sans fenêtre ; lancement sans vol de focus, ouverture réduite, délais. **« Détecter le bon processus »** pour une app lancée par un launcher (#117).
- **Options de fermeture** par dossier (avec l'app principale, dès qu'une app se ferme, à la dernière, jamais), délai pour rouvrir une app fermée par erreur.
- **Liens web** ouverts avec le dossier, dans le navigateur choisi, une fenêtre par navigateur (#46, #47).
- **Déclenchement avancé** : cascade entre dossiers (option), conditions d'ouverture (heures, jours, secteur, second écran), raccourci clavier global (#66).
- **Placement des fenêtres** : écran, zone et état par app, capture de la disposition actuelle, app au premier plan à la fin (#69, #160).
- **Profils** : plusieurs configurations indépendantes (bureau à trois écrans, portable…), bascule depuis l'interface ou la zone de notification, copie de dossiers entre profils (#159).
- **Zone de notification** : ouvrir ou fermer un dossier, activer ou désactiver, suspendre, changer de profil ; notifications en cas d'échec.
- **Interface** Fluent 2 claire et sombre, FR/EN, accessible (contraste élevé, clavier, lecteur d'écran), créée à la demande et détruite à la fermeture ; premier lancement guidé depuis les apps ouvertes ; journal d'activité ; diagnostic exportable aux données personnelles masquées.
- **Installation par utilisateur** (sans droits d'administrateur), démarrage avec Windows, **mise à jour automatique signée** et désinstallation propre (données conservées ou supprimées au choix).

### Sobriété
- Résident natif de moins de 640 Ko : CPU nul au repos, aucune activité disque ou réseau périodique, surveillance par événements de Windows.

### Licence
- MIT (#53).
