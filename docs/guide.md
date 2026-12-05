# Guide d'App Linker

App Linker ouvre et referme ensemble des apps que vous utilisez ensemble. Ce guide décrit tout ce que vous pouvez faire, dans l'ordre où vous en aurez besoin.

- [Installer](#installer)
- [Premier lancement](#premier-lancement)
- [Dossiers](#dossiers)
- [Les deux modes](#les-deux-modes)
- [À la fermeture](#à-la-fermeture)
- [Options d'une app](#options-dune-app)
- [Zone de notification](#zone-de-notification)
- [Paramètres](#paramètres)
- [Activité et problèmes](#activité-et-problèmes)
- [Raccourcis clavier](#raccourcis-clavier)
- [Mises à jour](#mises-à-jour)
- [Désinstaller](#désinstaller)
- [Confidentialité](#confidentialité)

## Installer
1. Téléchargez l'installateur (`…-Setup.exe`) depuis la page [Releases](https://github.com/Kahinh/app_linker/releases) du projet.
2. Lancez-le : l'installation se fait **pour votre compte uniquement, sans droits administrateur**, en quelques secondes. App Linker s'ouvre à la fin.

Tant que l'installateur n'est pas signé (décision en cours, #44), Windows SmartScreen peut afficher « Windows a protégé votre ordinateur » : choisissez **Informations complémentaires**, puis **Exécuter quand même**.

Où sont les fichiers :
- le programme : `%LOCALAPPDATA%\AppLinker.App` ;
- vos dossiers, réglages et journaux : `%LOCALAPPDATA%\AppLinker`. Ils survivent à une désinstallation si vous le souhaitez.

## Premier lancement
App Linker vous propose de relier tout de suite des apps : celles **ouvertes en ce moment** apparaissent en premier, les autres sont dans **Toutes les apps installées…**. Cochez au moins deux apps, choisissez comment elles sont liées (voir [les deux modes](#les-deux-modes)), puis **Créer le dossier**.

« Démarrer avec Windows » est proposé dès ce moment : App Linker attend alors discrètement dans la zone de notification à chaque ouverture de session.

## Dossiers
Un **dossier** réunit des apps qui vont ensemble : un jeu et son outil compagnon, un logiciel de musique et son contrôleur… Une même app peut appartenir à plusieurs dossiers.

![Écran Dossiers](images/dossiers-clair.png)

Dans un dossier :
- **Choisir une app** ajoute une app : installée, ouverte en ce moment, ou un fichier (`.exe`, raccourci `.lnk` ou `.url`). Vous pouvez aussi **glisser-déposer** une app ou un raccourci sur la fenêtre, ou sur un dossier de la liste.
- Les apps se **réordonnent** par glisser-déposer (poignée à gauche) ou avec les flèches : c'est l'ordre d'ouverture.
- **Activé** : un dossier désactivé ne réagit plus, sans rien fermer.
- **Ouvrir le dossier** / **Fermer le dossier** (dans la fenêtre ou depuis le [menu de l'icône](#zone-de-notification)) agissent tout de suite, sans attendre qu'une app se lance.
- Une suppression ou un retrait d'app peut être **annulé** quelques secondes avec **Annuler**.

## Les deux modes
| Mode | Ce qui se passe | Exemple |
|---|---|---|
| **App principale** (→) | Ouvrir l'app principale ouvre les **apps liées**. Les ouvrir, elles, ne lance pas l'app principale. | Ouvrir Dofus ouvre Map Traveller ; ouvrir Map Traveller seul ne lance pas Dofus. |
| **Groupe** (⇄) | Ouvrir **l'une** des apps ouvre les autres. | Ouvrir OBS ouvre Spotify, et inversement. |

Règles communes :
- Seules les apps que **vous** ouvrez déclenchent un dossier ; ce qu'App Linker ouvre lui-même ne déclenche rien en cascade.
- Une app déjà ouverte n'est jamais lancée une seconde fois.
- **Multicompte** : plusieurs fenêtres de l'app principale (deux comptes d'un même jeu) ? Les apps liées ne s'ouvrent qu'une fois, et ne se ferment qu'avec la dernière fenêtre.
- Une app partagée par deux dossiers ouverts reste ouverte tant que l'un d'eux en a besoin.

## À la fermeture
Chaque dossier choisit quand refermer ses apps :

| Option | Mode | Quand |
|---|---|---|
| Fermer les apps liées avec l'app principale | App principale | Quand la dernière fenêtre de l'app principale se ferme. |
| Fermer une app ferme tout le groupe | Groupe | Fermer l'une des apps ferme les autres. |
| Fermer le groupe quand j'ai fermé mes apps | Groupe | Seulement quand les apps que vous avez ouvertes sont toutes fermées. |
| Ne jamais fermer automatiquement | Les deux | Les apps restent ouvertes ; fermez le dossier quand vous voulez. |

- App Linker ne referme que **ce qu'il a ouvert**. Cochez **Fermer aussi les apps que j'ai ouvertes moi-même** pour qu'il ferme tout le dossier (toujours proprement, jamais de force).
- Le **délai avant de fermer** (Paramètres, 5 s par défaut) vous laisse le temps de rouvrir une app fermée par erreur : le dossier reste alors ouvert.
- La fermeture est une demande polie, comme un clic sur la croix : une app peut demander d'enregistrer. Si elle ne répond pas, elle reste ouverte, sauf si vous avez coché **Forcer la fermeture si l'app ne répond pas** pour cette app (après 10 s, et seulement si App Linker l'a ouverte).

## Options d'une app
Le crayon d'une app ouvre ses options :
- **Fichier à lancer**, **Arguments** (ex. un second compte : `--profile jeux`), **Dossier de départ** ; ou l'**Adresse** pour une app du Microsoft Store ou un lien `steam://`.
- **Processus à surveiller** : pour un *launcher* (Ankama Launcher, Steam, Battle.net…), le programme qui reste ouvert, par exemple `Dofus.exe`. App Linker lance le launcher et suit le jeu.
- **Forcer la fermeture si l'app ne répond pas** : en dernier recours, voir ci-dessus.

« Fichier introuvable » signale une app désinstallée ou déplacée : modifiez son fichier ou retirez-la.

## Zone de notification
L'icône d'App Linker reste dans la zone de notification (au besoin, derrière la flèche des icônes cachées).

**Un clic** sur l'icône ouvre le mini-menu, aussitôt : l'état d'App Linker, vos dossiers activés avec leurs apps, leur état (« 2 / 2 en cours ») et un bouton **Ouvrir** ou **Fermer** chacun, le profil actif, **Suspendre** / **Reprendre** et **Ouvrir App Linker**. Il se ferme dès que vous cliquez ailleurs ou appuyez sur Échap ; au clavier, Tab passe d'un bouton à l'autre et Entrée agit. Les dossiers en ouverture manuelle seulement portent la mention *manuel*.

**Un clic droit** ouvre le menu classique, qui fait de même en texte :
- **Ouvrir App Linker** (ou un double-clic sur l'icône) ;
- une action par dossier activé, d'après ce qui est **réellement ouvert** en ce moment, que vous ayez ouvert les apps vous-même ou depuis le menu :

  | Le menu affiche | Quand | Effet |
  |---|---|---|
  | **Ouvrir Dofus** | Aucune app du dossier n'est ouverte | Ouvre le dossier, comme si vous ouvriez l'app principale. |
  | **Ouvrir Dofus 1/2** et **Fermer Dofus** | Une partie seulement est ouverte | Ouvrir complète le dossier (rien n'est ouvert deux fois) ; Fermer le referme. |
  | **Fermer Dofus** | Toutes ses apps sont ouvertes | Referme ce qu'App Linker a ouvert (voir [À la fermeture](#à-la-fermeture)). |
  | *Ouverture de Dofus…* / *Fermeture de Dofus…* (grisé) | L'action est en cours | Rien : un second clic ne relance ni ne referme quoi que ce soit. |

  Une app requise par un autre dossier ouvert n'est jamais fermée ; une app qui demande d'enregistrer reste ouverte.
- **Dossiers activés** : cochez ou décochez chaque dossier ;
- **Suspendre** : plus aucun dossier ne réagit jusqu'à **Reprendre** (rien n'est fermé, les actions sur les dossiers sont grisées) ;
- **Quitter** : App Linker s'arrête ; vos apps restent ouvertes.

Fermer la fenêtre d'App Linker ne l'arrête pas : la fenêtre est libérée de la mémoire, l'icône et la surveillance continuent.

## Paramètres
![Paramètres](images/parametres-sombre.png)

- **Démarrer avec Windows** ; **Me prévenir quand une app ne s'ouvre pas** (une notification Windows, seulement en cas de problème) ; **Langue** (comme Windows, français ou anglais).
- **Délai avant de fermer** ; **Au démarrage, ouvrir les apps manquantes** (si l'app principale d'un dossier est déjà ouverte quand App Linker démarre).
- **À propos** : version, **Ouvrir le dossier des journaux**, **Exporter le diagnostic…** (voir ci-dessous).

## Activité et problèmes
- **Activité** liste ce qu'App Linker a fait récemment : dossiers ouverts et fermés, apps ouvertes, échecs et leur raison. Une app qui ne s'est pas ouverte peut être relancée avec **Réessayer**.
- « Lancée, mais pas détectée » : l'app s'est ouverte sous un autre nom de programme (cas des launchers). Indiquez le **Processus à surveiller**.
- Si App Linker s'arrête de façon inattendue, un rapport est enregistré sur votre ordinateur et une notification vous le signale au démarrage suivant.
- **Exporter le diagnostic…** crée un fichier `.zip` (réglages, journaux, rapports de plantage, version de Windows) à joindre vous-même à un [signalement](https://github.com/Kahinh/app_linker/issues). **Masquer mon nom d'utilisateur dans les chemins** est coché par défaut.

## Raccourcis clavier
| Touche | Action |
|---|---|
| Ctrl + N | Nouveau dossier |
| Ctrl + F | Rechercher une app à ajouter |
| F2 | Renommer le dossier |
| Suppr | Retirer l'app ou supprimer le dossier sélectionné (annulable) |
| Ctrl + , | Paramètres |
| Échap | Fermer la fenêtre |

## Mises à jour
À chaque démarrage, App Linker cherche une nouvelle version. S'il en trouve une, il la télécharge, vérifie sa signature, l'installe et redémarre de lui-même, en quelques secondes. Vos apps restent ouvertes et vos dossiers continuent de les suivre. Une version plus ancienne n'est jamais installée. Si un dossier est en train de se fermer, la mise à jour attend qu'il ait fini. Pour la désactiver : **Paramètres › À propos › Mettre à jour automatiquement**. Vous pouvez aussi installer une version par-dessus à la main : vos dossiers et réglages sont conservés.

## Désinstaller
**Paramètres Windows › Applications › Applications installées › App Linker › Désinstaller**. App Linker s'arrête (vos apps restent ouvertes), retire son démarrage avec Windows, puis vous demande s'il faut aussi supprimer vos dossiers, réglages et journaux. Par défaut, ils sont conservés pour une réinstallation.

## Confidentialité
- **Aucune télémétrie**, aucun compte, aucune publicité.
- Une seule requête réseau : la recherche de mise à jour, une fois par démarrage, sur GitHub (désactivable). Aucune donnée personnelle n'est envoyée.
- Journaux et rapports de plantage restent sur votre ordinateur (`%LOCALAPPDATA%\AppLinker\logs`), bornés en taille. Le diagnostic n'est créé que si vous le demandez, et c'est vous qui le transmettez.
- App Linker ne demande jamais de droits administrateur, ne lit pas la mémoire des autres programmes et ne ferme jamais une app qu'il n'a pas ouverte, sauf si vous le lui demandez.
