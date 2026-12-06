# Journal des modifications

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) ; versions [SemVer](https://semver.org/lang/fr/).

## [1.0.1] — 2026-12-06

### Modifié
- **Fermer un dossier ferme vraiment ses apps** : une app ouverte par App Linker qui ne se ferme pas d'elle-même est arrêtée 10 s après la demande de fermeture, ou tout de suite si elle n'a plus de fenêtre (réduite dans la zone de notification, « Masquée »). Jamais pendant qu'elle vous pose une question (« Enregistrer ? »), et jamais une app que vous avez ouverte vous-même. Désactivable par app : « Arrêter l'app si elle ne se ferme pas » (#182).
- **La fenêtre des liens se ferme avec le dossier** quand ils s'ouvrent dans une nouvelle fenêtre. Déjà fermée par vous : rien n'est fait. Des onglets ajoutés à une fenêtre existante ne sont jamais fermés (#182).

### Corrigé
- **Fermeture des apps Tauri** (MapTraveller…) : fermée par son dossier, une telle app restait ouverte, sans fenêtre, impossible à rouvrir ou à fermer. App Linker demandait aussi la fermeture de ses fenêtres techniques invisibles à l'œil. Il ne vise désormais que les fenêtres d'app, comme la croix de la fenêtre. Le placement des fenêtres suit la même règle (#180).

## [1.0.0] — 2026-12-06

Première version stable : tout ce qu'apportent les versions candidates 1.0.0-rc.1 à rc.3, plus la recherche de mise à jour à la demande.

### Ajouté
- **Rechercher une mise à jour** dans Paramètres › À propos : App Linker indique s'il est à jour ou quelle version est disponible, puis **Installer et redémarrer** l'installe et rouvre l'interface. Refusé tant qu'un dossier se ferme.
- **Fenêtre « Masquée »** dans le placement d'un dossier : une app ouverte par le dossier démarre sans fenêtre et reste accessible par son icône de la zone de notification (#177).

### Corrigé
- **Mise à jour automatique** : les versions 1.0.0-rc.x ne se mettaient jamais à jour, car elles étaient publiées en préversion et le flux de mise à jour ne lit que la dernière version stable. Elles passent à la 1.0.0 au prochain démarrage.

## [1.0.0-rc.3] — 2026-12-05

Troisième version candidate à la V1.0 : un vrai mini-menu dans la zone de notification et un logo.

### Ajouté
- **Mini-menu instantané** : un clic sur l'icône de la zone de notification affiche l'état d'App Linker et vos dossiers activés, avec leurs apps, leur état (« 2 / 2 en cours ») et un bouton **Ouvrir** ou **Fermer** chacun. On y trouve aussi le profil actif, **Suspendre** / **Reprendre** et **Ouvrir App Linker**. Clair ou sombre comme Windows, couleur d'accent du système, utilisable au clavier (Tab, Entrée, Échap). Le clic droit garde le menu classique (#174).
- **Logo « Maillons »** : deux anneaux entrelacés, sur l'exécutable, le raccourci du menu Démarrer, l'installateur et l'interface (#172).

### Sobriété
- Le mini-menu est dessiné par le résident lui-même, sans navigateur intégré. Il s'affiche en 16 ms et ne laisse rien en mémoire une fois fermé. Il est éprouvé par un banc de 200 ouvertures, sans aucune fuite.
- `applinker.exe` pèse 586 Ko, contre 597 Ko en 1.0.0-rc.2, malgré le mini-menu et le logo : l'interface est lancée sans passer par la gestion de processus de la bibliothèque standard. Au repos : CPU 0,000 %, RAM privée 1,9 Mo.

## [1.0.0-rc.2] — 2026-12-05

Deuxième version candidate à la V1.0 : nouvelle interface et dossiers ouverts à la demande.

### Ajouté
- **Dossier ouvert à la demande** : l'option « Ouvrir automatiquement » se désactive par dossier ; ses apps ne l'ouvrent plus, seuls « Ouvrir le dossier », le menu de l'icône et son raccourci l'ouvrent. Réglable dès la création ; « manuel » dans la liste des dossiers (#169).

### Modifié
- **Nouvelle interface « console »** : rail de navigation avec l'état d'App Linker, palette opaque plus contrastée en clair et en sombre, en-tête de dossier compact (#168).
- **Apps et liens web dans une seule liste**, avec l'icône de chaque app et celle du navigateur pour les liens ; l'écran Fenêtres montre les écrans avec les icônes des apps placées (#168).
- Interface plus sobre : état d'App Linker relu sans clignotement ni journal répété, écrans et navigateurs lus seulement quand ils servent (#170).

### Corrigé
- Les conditions d'un dossier (heures, jours…) ne bloquent plus son ouverture demandée à la main quand l'app qui le déclenche n'était pas lancée (#169).
- Textes : « Écran principal », exemple de fermeture sans app principale choisie ; « non détectée » signalé en avertissement dans l'activité (#170).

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
