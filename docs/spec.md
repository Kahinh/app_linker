# Spécification fonctionnelle — App Linker

> Statut : **v1, validée** (issue #2). Source de vérité opérationnelle pour Claude : skill `domain-model`. Les deux documents évoluent ensemble.

## 1. Vocabulaire

Le vocabulaire visible est fixé par [`design/glossaire.md`](design/glossaire.md) : **App**, **Lien**, **Dossier**, modes **Groupe** et **App principale**, **Apps liées**, **Suspendre/Reprendre**, **Désactivé**.

| Terme technique | Définition |
|---|---|
| **Élément** | Membre d'un dossier : une App ou un Lien. |
| **Instance** | Processus en cours correspondant à une App : `(pid, creation_time, image_path)` + origine. |
| **Origine** | `User` (ouverte par l'utilisateur ou un autre programme) ou `AppLinker` (lancée par App Linker), retenue à travers un redémarrage du résident (`launched.tsv`, #140). |
| **Déclencheur** | Instance d'origine `User` qui provoque l'activation d'un dossier. |
| **Activation** | Période entre le déclenchement d'un dossier et sa fermeture. |

## 2. App : lancer ≠ surveiller

Une App possède deux facettes (voir skill `app-compat` et l'inventaire [`compat.md`](compat.md)) :

| Facette | Contenu | Exemple |
|---|---|---|
| **Cible de lancement** | `exe` + `args` + `workingDir`, **ou** `uri` (`steam://…`), **ou** `aumid` (app Store) | `Ankama Launcher.exe` |
| **Signature de détection** | Un ou plusieurs noms/chemins d'image | `Dofus.exe` |

- Par défaut la signature = l'exe de lancement ; elle est **obligatoire** pour une cible `uri` ou `aumid`.
- Correspondance : chemin complet normalisé (casse ignorée, séparateurs unifiés, variables d'environnement développées) ; repli sur le nom d'image seul si `matchByName` (apps à dossier versionné).
- Fenêtre de grâce au lancement : 30 s (`graceMs`), la sortie de l'exe lancé n'est un échec que si aucune signature n'apparaît.
- **Détecter le bon processus** (#117) : depuis une app « lancée, mais pas détectée », l'interface lance l'app puis observe 30 s au plus les nouveaux processus (arrêt anticipé quand une nouvelle fenêtre est restée ouverte 5 s) ; elle propose d'abord ceux qui ont une fenêtre, puis le dossier d'installation le plus proche de l'exe lancé (même éditeur), jamais l'exe lancé ni un composant de Windows. Le nom choisi devient la signature. L'observation a lieu dans l'interface, à la demande : rien au repos, rien dans le résident. Si l'app déclenche un dossier, ce lancement le déclenche comme une ouverture par l'utilisateur.
- Options par App : `startMinimized`, `launchDelayMs`, `canCloseGracefully` (déduit puis surchargeable), `forceKill`.

## 3. Dossier

| Champ | Type | Défaut |
|---|---|---|
| `name` | texte | — |
| `mode` | `group` \| `main` | — |
| `mainApp` | id d'App (mode `main` uniquement) | — |
| `items` | liste ordonnée d'ids d'App | — |
| `links` | liste ordonnée d'ids de Lien (#46) | vide |
| `enabled` | booléen | `true` |
| `closePolicy` | `withMain` \| `anyApp` \| `lastTrigger` \| `never` | `withMain` (main), `anyApp` (group) |
| `closeScope` | `openedByAppLinker` \| `all` | `all` pour `anyApp`, sinon `openedByAppLinker` |
| `closeDelayMs` | entier | `5000` |
| `linksWindow` | `dedicated` \| `existing` | `dedicated` |
| `autoLaunch` | booléen (#169) ; écrit seulement à `false` | `true` |
| `cascade` | booléen (#66) | `false` |
| `conditions` | `hours {from,to}` (minutes, fin exclue, peut passer minuit), `days` (1 = lundi … 7), `onAcPower`, `externalDisplay` (#66) | aucune |
| `hotkey` | `Ctrl+Alt+D` : Ctrl, Alt ou Win obligatoire, touche A–Z, 0–9 ou F1–F24 (#66) | aucun |
| `placements` | par fenêtre (`target` : `{app}` ou `links`) : `display` (identifiant stable), `zone` (`full`, moitiés, quarts, tiers ou `{custom:{x,y,w,h}}` en millièmes de la zone de travail), `state` (`normal`, `maximized`, `minimized`, `hidden` : fenêtre masquée, l'app reste joignable par son icône de notification) (#69) | aucun |
| `foreground` | id d'App du dossier, mise au premier plan une fois tout ouvert (#160) | aucune |

Racine : `profiles` (liste `{id, name, apps?, links?, folders?}`) et `activeProfile` (#159), absents avec un seul profil.

Validation : `mode = main` ⇒ `mainApp` défini, est une App et appartient à `items` ; `closePolicy` compatible avec le mode (`withMain` ⇔ `main` ; `anyApp`/`lastTrigger` ⇔ `group`) ; au moins une app et deux éléments (apps et liens), sans répétition ; conditions bien formées ; raccourcis valables et distincts ; un placement par fenêtre, pour une app du dossier (ou ses liens s'il en a), zone d'au moins 5 % de côté ; `foreground` est une app du dossier ; aucun cycle de cascade (A ouvre une app qui déclenche B, qui ouvre une app qui déclenche A). Côté apps : identifiants uniques, chemin d'exe et `workingDir` absolus (revérifiés après expansion des variables, au lancement), pas d'arguments pour un script `.bat`/`.cmd`, `aumid` limité à `[A-Za-z0-9._!-]` sans `..`, `detect` obligatoire pour `uri`/`aumid`, pas deux apps identiques (même cible, mêmes arguments, même signature — des arguments différents, ex. un second compte, font deux apps).

## 4. Comportement

### 4.0 Liens web (#46, #47)
Un **Lien** (`config.links` : `id`, `url`, `name?`, `browser?`) est une cible seulement : il ne déclenche jamais un dossier et n'est jamais fermé.
- Ouverts **une fois par activation voulue par l'utilisateur** (déclencheur ou « Ouvrir le dossier » d'un dossier fermé), **après** les apps ; jamais par une réconciliation (redémarrage d'App Linker, reprise de veille), ni quand on rouvre un dossier déjà actif.
- Un onglet par lien, **une fenêtre par navigateur** (`linksWindow = dedicated`) ou des onglets de la fenêtre courante (`existing`). Navigateur : celui de Windows, ou un navigateur installé (clé `StartMenuInternet`, ex. `FIREFOX.EXE`) ; s'il est introuvable, repli sur celui de Windows et notification.
- Adresses : `http`/`https` ouvertes par le navigateur ; un protocole d'app (`steam://…`) est confié à son gestionnaire, après confirmation à la saisie ; schémas refusés comme pour les apps (R-L1).
- Non implémenté (pistes) : fermeture de la fenêtre de liens avec le dossier, délai par lien, favicons.

### 4.0 bis Déclenchement avancé (#66)
- **Ouverture automatique** (`autoLaunch`, par dossier, #169) : désactivée, aucun déclencheur n'ouvre le dossier ; seuls « Ouvrir le dossier » (interface, menu de l'icône) et le raccourci l'ouvrent. Ouvert ainsi, il se comporte comme les autres (placement, liens, fermeture). Une ouverture à la demande n'en fait pas une ouverture automatique pour la suite : son déclencheur est réservé jusqu'à son démarrage, puis oublié (aussi en cas d'échec du lancement). Les conditions ne s'appliquent qu'à l'ouverture automatique.
- **Cascade** (`cascade`, par dossier) : les apps qu'App Linker ouvre pour ce dossier peuvent déclencher d'autres dossiers tant qu'il est actif. Sans l'option, ce qu'App Linker lance ne déclenche rien. Les cycles sont refusés à l'enregistrement.
- **Conditions** : un déclencheur n'active le dossier que si elles sont réunies au moment où il s'ouvre (heure locale, jour, secteur, plus d'un écran). Hors conditions, le dossier reste inactif et ne fermera rien. « Ouvrir le dossier » et le raccourci les ignorent : ce sont des choix explicites. L'environnement est relevé à l'événement, seulement si un dossier a des conditions ; aucune surveillance, aucun minuteur.
- **Raccourci global** (`RegisterHotKey`, `WM_HOTKEY`) : ouvre le dossier fermé, ferme le dossier ouvert. Un raccourci déjà pris par une autre app est signalé par une notification. Coût au repos nul.

### 4.0 ter Placement des fenêtres et premier plan (#69, #160)
- Une fois par **activation voulue par l'utilisateur**, après les lancements et les liens (commande `Arrange`) : chaque fenêtre qui a un placement est mise sur son écran, dans sa zone, dans son état. Jamais lors d'une réconciliation.
- **La fenêtre que l'utilisateur a ouverte lui-même (le déclencheur) ne bouge jamais.** Après « Ouvrir le dossier », toutes les apps sont ouvertes par App Linker et toutes sont placées.
- Fenêtre attendue sans minuteur au repos : la création de fenêtres est signalée par le hook shell déjà enregistré ; un minuteur borné (le délai de détection de l’app, 15 s pour la fenêtre des liens) n'existe que pendant un placement, suivi d'une seconde passe 1,5 s plus tard (apps qui se repositionnent elles-mêmes).
- Écran débranché → écran principal (journalisé). La fenêtre des liens n'est placée qu'avec `linksWindow = dedicated`.
- `foreground` : l'app passe au premier plan à la fin (sinon : placée en haut de la pile sans voler le focus si Windows refuse l'activation).
- « Capturer la disposition actuelle » relève écran, zone et état des fenêtres ouvertes des apps du dossier.
- Limites : les jeux en plein écran exclusif et certaines apps imposent leur position ; les apps du Store partagent le processus `ApplicationFrameHost` et ne sont placées que si leur signature désigne leur fenêtre ; agrandir une fenêtre l'active.

### 4.0 quater Profils (#159)
- `config.profiles` (ordre d'affichage) et `config.activeProfile` : plusieurs jeux indépendants d'apps, de liens et de dossiers (placements compris). Sans profils, un seul profil implicite : la configuration reste lisible par une version antérieure.
- Le contenu du profil actif est à la racine (`apps`, `links`, `folders`) ; l'entrée du profil actif dans `profiles` ne garde que son nom. Le moteur ne voit donc que le profil actif : seuls ses dossiers, raccourcis et entrées de menu existent.
- Bascule depuis l'interface ou le sous-menu « Profil » de l'icône ; enregistrée, donc mémorisée entre les redémarrages. **Elle ne lance ni ne ferme rien** : comme tout changement de configuration, les dossiers du nouveau profil dont un déclencheur tourne déjà deviennent actifs sans lancement.
- Copier un dossier vers un autre profil : ses apps et liens sont repris si le profil a déjà la même cible (même adresse), sinon copiés ; identifiants rendus uniques ; raccourci déjà pris dans ce profil retiré. La copie est indépendante.
- Écran absent dans un profil : repli sur l'écran principal (#69).
- Validation : identifiants uniques, noms non vides, profil actif connu et sans contenu dans son entrée ; chaque profil rangé doit être valable une fois rendu actif.

### 4.1 Mode App principale
1. Première instance d'origine `User` de `mainApp` → lancer les autres éléments non déjà en cours, dans l'ordre, chacun après son `launchDelayMs`.
2. Instances supplémentaires de `mainApp` → rien.
3. Dernière instance de `mainApp` terminée → attendre `closeDelayMs` ; si aucune instance n'est réapparue, appliquer `closePolicy`.
4. Ouvrir/fermer une app liée n'agit jamais sur `mainApp`.

### 4.2 Mode Groupe
1. Première instance d'origine `User` d'un élément → lancer les autres non déjà en cours.
2. Fermeture selon `closePolicy` :
   - `anyApp` : une App du groupe dont la **dernière** instance se termine → fermer toutes les autres ;
   - `lastTrigger` : plus aucune instance `User` d'un élément du groupe → fermer ;
   - `never` : rien.

### 4.3 Fermeture
- Périmètre : `closeScope` ; une App requise par un autre dossier **actif et activé** n'est jamais fermée.
- Procédé : `WM_CLOSE` aux fenêtres principales → attente → `TerminateProcess` seulement si `forceKill` (défaut, #182) **et** origine `AppLinker` **et** aucune question en attente.
- Pendant la fermeture, le dossier est en état `Closing` : les terminaisons qui en résultent ne redéclenchent rien.

### 4.4 Machine à états d'un dossier

```
Idle ──déclencheur──▶ Active ──condition de fermeture──▶ PendingClose ──délai écoulé──▶ Closing ──toutes fermées──▶ Idle
                        ▲                                   │
                        └──────── réouverture ──────────────┘
Disabled ◀── enabled=false (depuis tout état, sans rien fermer)
Suspended (global) : les événements sont ignorés ; à la reprise, réconciliation sans lancement.
```

## 5. Invariants

Les 13 invariants du skill `domain-model` s'appliquent. Rappel des plus critiques :
1. Seules les instances `User` déclenchent → pas de cascade par défaut ; la cascade opt-in (#66) est vérifiée sans cycle.
2. Jamais de doublon de lancement.
3. On ne ferme que ce que `closeScope` autorise, après vérification d'identité.
4. Une app ouverte par App Linker puis fermée par l'utilisateur n'est jamais relancée pendant l'activation.
5. Plafond de relances (3 tentatives) puis notification.

## 6. Réconciliation

Au démarrage, à la reprise de veille, au déverrouillage et à la reprise après suspension :
- snapshot des processus ; les instances déjà présentes sont marquées `User` (on ne les a pas lancées) ;
- un dossier dont un déclencheur tourne déjà passe `Active` **sans lancer** ce qui manque au démarrage d'App Linker (option `launchOnStartupReconcile`, défaut `false`) ;
- aucune fermeture déclenchée par la réconciliation elle-même.

## 7. Scénarios de référence

| # | Contexte | Action | Résultat attendu |
|---|---|---|---|
| S1 | Principal Dofus → {Map Traveller} | ouvrir Dofus | Map Traveller lancé une fois |
| S2 | S1 + 2 clients Dofus | fermer le 1er client | rien |
| S3 | S2 | fermer le 2e client | après 5 s, Map Traveller fermé |
| S4 | S3 | rouvrir Dofus pendant le délai | rien n'est fermé |
| S5 | Principal, Map Traveller déjà ouverte par l'utilisateur | ouvrir puis fermer Dofus | Map Traveller non fermée (`openedByAppLinker`) |
| S6 | Groupe {A,B,C} `anyApp` | ouvrir B | A et C lancés |
| S7 | S6 | fermer A (ouverte par App Linker) | B et C fermés, une seule fois, sans boucle |
| S8 | Groupe {A,B,C} `lastTrigger` | ouvrir B puis fermer A | rien |
| S9 | S8 | fermer B | C fermée ; A, déjà fermée par l'utilisateur, n'est pas relancée |
| S10 | X dans Groupe F1 {X,Y} et Principal F2 (X → Z) | ouvrir X | Y et Z lancés |
| S11 | S10 + Y requise par F3 actif | fermer X | Z fermé, Y conservé |
| S12 | Principal, app liée introuvable | ouvrir la principale | notification, 3 tentatives max, les autres éléments lancés |
| S13 | Principal, launcher qui quitte vite | ouvrir | pas d'échec si la signature apparaît pendant la fenêtre de grâce |
| S14 | Dossier désactivé pendant l'activation | — | rien n'est fermé |
| S15 | App Linker démarre alors que Dofus tourne | — | dossier `Active`, rien lancé, rien fermé |

## 8. Configuration v1

Fichier `%LOCALAPPDATA%\AppLinker\config\config.json` :

```json
{
  "schemaVersion": 1,
  "settings": { "startWithWindows": true, "notifyErrors": true, "closeDelayMs": 5000, "language": "system", "checkForUpdates": true },
  "apps": [
    { "id": "dofus", "name": "Dofus", "launch": { "exe": "C:\\Users\\me\\AppData\\Local\\Ankama\\Dofus\\Dofus.exe" } },
    { "id": "maptraveller", "name": "Map Traveller", "launch": { "exe": "C:\\Tools\\MapTraveller\\MapTraveller.exe" },
      "detect": ["MapTraveller.exe"], "startMinimized": false },
    { "id": "discord", "name": "Discord",
      "launch": { "exe": "C:\\Users\\me\\AppData\\Local\\Discord\\Update.exe", "args": ["--processStart", "Discord.exe"] },
      "detect": ["Discord.exe"], "startMinimized": true, "launchDelayMs": 3000 }
  ],
  "folders": [
    { "id": "f-dofus", "name": "Dofus", "mode": "main", "mainApp": "dofus",
      "items": ["dofus", "maptraveller", "discord"], "closePolicy": "withMain" }
  ]
}
```

Champs inconnus conservés à la réécriture (compatibilité ascendante) ; `schemaVersion` gouverne les migrations.

Fichiers voisins :
- `config.json.bak` : version précédente, reprise si `config.json` est illisible.
- `config.json.v{N}.bak` : dernière configuration au schéma `N`, conservée à la première écriture après un changement de schéma (mise à jour ou retour arrière). Le chargement n'écrit jamais rien.
- Retour à une version plus ancienne : si `config.json` a un schéma plus récent, la version ancienne reprend `config.json.v{son schéma}.bak` ; à défaut, elle refuse la configuration et tourne à vide sans la modifier.

## 9. Hors périmètre v1 (Future)
Lancement en arrière-plan par app (le premier plan final, #160, en tient lieu).
