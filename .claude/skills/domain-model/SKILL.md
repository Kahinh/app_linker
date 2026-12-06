---
name: domain-model
description: Source de vérité de la sémantique métier d'App Linker - apps, dossiers, mode Groupe, mode Principal, liens web, déclencheurs, comptage de références, fermeture. À charger avant de concevoir, coder, tester ou relire toute logique de règles.
---

# Modèle métier App Linker

> Si une règle ci-dessous change, mettre à jour ce fichier **et** `docs/spec.md` (#2) dans la même PR.

## Entités

| Entité | Définition |
|---|---|
| **App** | Deux facettes : **cible de lancement** (exe + args + répertoire, URI/protocole, ou AUMID Store) et **signature de détection** (un ou plusieurs noms/chemins d'image, par défaut l'exe lancé). Options : démarrer réduit, délai, fermeture propre possible ou non. Définie une fois, référencée par N dossiers. Voir skill `app-compat`. |
| **Lien** *(Future)* | URL + libellé + **navigateur** (`default` ou un navigateur installé précis, ex. Firefox, Chrome). Cible uniquement. |
| **Dossier** | Nom, mode, liste ordonnée d'éléments (apps, liens), options : `enabled`, `autoLaunch`, `closePolicy`, `closeScope`, `closeDelay`, `forceKill`, `linksWindow`. Les options de fermeture sont choisies **dès la création** du dossier. |
| **Instance** | Processus en cours correspondant à une App : PID + date de création + origine (`User` ou `AppLinker`). |

## Modes

**Mode 1 — Groupe** (symétrique)
- Une app du dossier démarrée **par l'utilisateur** → lancer les autres éléments non déjà ouverts (apps + liens).
- Fermeture selon `closePolicy` (ci-dessous).

**Mode 2 — Principal** (asymétrique)
- Première instance de l'app principale → lancer les apps liées et ouvrir les liens.
- Dernière instance de la principale fermée → **fermer toutes les apps liées** (et la fenêtre de liens si `linksWindow = dedicated`). Comportement par défaut.
- Ouvrir ou fermer une app liée n'agit **jamais** sur la principale. La principale est forcément une App (pas un Lien).

## Fermeture (option par dossier, choisie à la création, modifiable ensuite)

`closePolicy` — **quand** fermer :

| Valeur | Mode | Règle | Défaut |
|---|---|---|---|
| `withMain` | Principal | La fermeture de la principale (dernière instance) ferme toutes les apps liées | ✅ Principal |
| `anyApp` | Groupe | La fermeture de **n'importe quelle** app du groupe (plus aucune instance de cette app) ferme tout le groupe | ✅ Groupe |
| `lastTrigger` | Groupe | Le groupe se ferme quand plus aucune app ouverte par l'utilisateur ne tourne | |
| `never` | les deux | App Linker ouvre mais ne ferme jamais | |

`closeScope` — **quoi** fermer :
- `openedByAppLinker` : uniquement ce qu'App Linker a ouvert.
- `all` : aussi les apps du dossier que l'utilisateur avait ouvertes lui-même.
- Défauts : `all` pour `anyApp` (« fermer tout le groupe » n'a de sens qu'ainsi), `openedByAppLinker` pour `withMain` et `lastTrigger`.
- Les apps ouvertes par l'utilisateur sont **toujours** fermées proprement (`WM_CLOSE`, l'app peut demander d'enregistrer), jamais tuées, même si `forceKill` est actif.
- Les apps ouvertes par App Linker sont **arrêtées** si elles ne se ferment pas (`forceKill`, actif par défaut, désactivable par app, #182) : 10 s après `WM_CLOSE`, tout de suite sans fenêtre (réduite dans la zone de notification, masquée) ; jamais pendant qu'elles posent une question (fenêtre principale désactivée par une fenêtre modale). Fermer le dossier ferme ses apps.

Règles de fermeture :
- **Pas de réaction en chaîne** : pendant qu'un dossier se ferme (état `Closing`), les sorties des apps qu'il ferme ne redéclenchent rien.
- **Multicompte** : une app est « fermée » quand sa **dernière** instance se termine (fermer un client sur deux ne déclenche rien).
- **Partage entre dossiers** : une app requise par un autre dossier encore actif n'est pas fermée (comptage de références), quel que soit `closeScope`.
- **Anti-rebond** : `closeDelay` (défaut quelques secondes) avant d'agir ; une réouverture pendant ce délai annule la fermeture.

## Liens web (#46, #47 — livrés)
- Modèle : `config.links` (`id`, `url`, `name?`, `browser?`), référencés par `folder.links` ; un dossier garde au moins une app (un lien ne déclenche rien).
- Ouverts par la commande `OpenLinks(folder)`, émise après les lancements d'une activation voulue par l'utilisateur (déclencheur, « Ouvrir le dossier » d'un dossier fermé, réouverture après fermeture) — jamais par la réconciliation.
- Chaque lien a son **navigateur** : par défaut celui de Windows, ou un navigateur installé choisi (google.com dans Firefox, facebook.com dans Chrome).
- Les liens d'un dossier s'ouvrent **ensemble, une fenêtre par navigateur, un onglet par lien** — jamais une fenêtre par lien.
- Navigateur choisi désinstallé → repli sur le navigateur par défaut + notification (si les notifications d'erreur sont actives) et journal.
- `linksWindow` : `dedicated` (nouvelle fenêtre réservée au dossier, défaut) ou `existing` (onglets ajoutés à la fenêtre courante du navigateur).
- La fenêtre `dedicated` est reconnue à son apparition (prochaine fenêtre du navigateur dans les 15 s) et fermée avec le dossier (`Command::CloseLinks`, #182), onglets ajoutés par l'utilisateur compris ; déjà fermée, rien n'est fait. Les onglets ajoutés à une fenêtre `existing` ne sont jamais fermés. *Non implémenté* : délai par lien, favicons.
- Un lien ne déclenche jamais un dossier.

## Placement des fenêtres (#69) et premier plan (#160)
- `folder.placements` : par fenêtre (`{app}` ou `links`), écran (identifiant stable), zone (plein, moitiés, quarts, tiers, personnalisée en millièmes) et état (normal, agrandi, réduit). Écran absent → écran principal.
- Appliqué une fois par activation voulue par l'utilisateur, après les lancements et les liens (commande `Arrange`), jamais par la réconciliation.
- **Ne déplace jamais l'app déclencheuse** ouverte par l'utilisateur ; la fenêtre des liens seulement en `linksWindow = dedicated`.
- `folder.foreground` : app mise au premier plan à la fin.
- Placement non garanti (plein écran exclusif, apps qui se repositionnent, Store via `ApplicationFrameHost`).

## Profils (#159)
- Jeux indépendants d'apps, liens et dossiers ; un seul actif, dont le contenu est à la racine de la config (le moteur ne voit que lui). Aucun profil : un seul, implicite.
- Changer de profil (interface ou menu de l'icône) **ne lance ni ne ferme rien** ; c'est un changement de configuration ordinaire, mémorisé.
- Copier un dossier vers un profil : apps/liens repris s'ils existent déjà (même cible), sinon copiés ; la copie est indépendante.

## Invariants

1. **Déclencheurs** : seules les instances d'origine `User` déclenchent. Ce qu'App Linker lance ne déclenche rien → **pas de cascade par défaut**. Exception opt-in (#66) : `folder.cascade` laisse ses apps ouvertes par App Linker déclencher d'autres dossiers tant qu'il est actif ; les cycles sont refusés par la validation. Les `conditions` (heures, jours, secteur, second écran) filtrent l'activation par un déclencheur, jamais « Ouvrir le dossier » ni le raccourci global. `folder.autoLaunch = false` (#169) : aucun déclencheur n'ouvre le dossier, seules les demandes explicites (interface, menu, raccourci) l'ouvrent ; le moteur retient l'app demandée (`requested`) pour reconnaître son démarrage comme voulu, puis l'oublie.
2. **Pas de doublon** : jamais lancer une app déjà en cours (quelle que soit l'origine) ; jamais plus d'une fenêtre de liens par activation.
3. **Comptage de références** : une instance `AppLinker` reste ouverte tant qu'au moins un dossier actif la requiert.
4. **On ne ferme que ce que `closeScope` autorise** (par défaut ce qu'App Linker a ouvert), toujours après vérification PID + date de création + chemin.
5. **Fermeture manuelle** : si l'utilisateur ferme une app ouverte par App Linker, on ne la relance jamais pendant cette activation ; elle déclenche la fermeture du groupe seulement si `closePolicy = anyApp`.
6. **Anti-rebond** : un redémarrage rapide d'un déclencheur (fenêtre configurable) n'entraîne ni fermeture ni relance.
7. **Plafond de relances** : échec de lancement → au plus N tentatives, puis notification, jamais de boucle.
8. **Réconciliation** : au démarrage, à la reprise de veille et à la reprise après suspension, reconstruire l'état depuis un snapshot sans lancements en rafale.
9. **Liens** : ouverts une seule fois par activation, une fenêtre par navigateur ; jamais déclencheurs ; jamais fermés.
10. Quitter App Linker ne ferme pas les apps gérées (par défaut).
11. **Fenêtre de grâce au lancement** : une sortie rapide de l'exe lancé (launcher, hand-off d'instance unique) n'est pas un crash tant que la signature de détection apparaît dans le délai.
12. **Ordre et délai** : les éléments d'un dossier sont lancés dans l'ordre de la liste, avec un délai optionnel par élément.
13. **Action manuelle** : « Ouvrir le dossier » depuis l'UI/le tray se comporte comme un déclenchement utilisateur ; « Fermer le dossier » ne ferme que ce qu'App Linker a ouvert.

## Forme du RuleEngine

Implémenté dans `applinker_core::engine` (`Engine::handle(event, now) -> Vec<Command>`, puis `next_deadline()`).
```
événements : Started(processus), Exited(clé), Launched(app), LaunchFailed{app, raison},
             Reconcile{processus, startup}, ConfigChanged(config), OpenFolder(dossier),
             CloseFolder(dossier), Pause, Resume, Tick
commandes  : Launch(app), Close{processus, app, force}, Notify(LaunchFailed | NotDetected)
```
- Fonction pure, déterministe, sans I/O ; les effets sont exécutés par le contrôleur (`platform`).
- L'origine d'un processus (`User`/`AppLinker`) est déduite par le moteur : un processus qui apparaît pendant qu'un lancement de son app est en cours (commande envoyée ou fenêtre de grâce) est d'origine `AppLinker`. L'origine survit à un redémarrage du résident (plantage, « Quitter », mise à jour) : les processus lancés sont retenus dans `launched.tsv`, à côté de la configuration, avec leur PID, leur date de création et leur chemin. Ce fichier n'est écrit que lorsque cet ensemble change. À la réconciliation de démarrage, un processus reprend son origine seulement si les trois concordent ; sinon il est vu comme ouvert par l'utilisateur (#140). Un lancement déjà parti dont le dossier n'est plus actif (fermé pendant la fenêtre de grâce d'un launcher) est refermé dès l'apparition de son processus, sauf en suspension ou si un autre dossier actif le requiert ; la réconciliation, elle, ne ferme jamais rien (#139). Seule la racine d'une app multi-processus compte, à l'instantané comme au shell hook (#139). La suspension annule aussi les arrêts forcés déjà programmés. Si le déclencheur s'est fermé pendant l'arrêt du résident, les apps retrouvées restent ouvertes jusqu'à la prochaine fermeture du dossier.
- Pas de minuteur périodique : l'appelant arme un seul minuteur ponctuel sur `next_deadline()` et renvoie `Tick`.
- Clé d'identité d'un processus : PID + date de création ; `Close` porte aussi le chemin d'image pour la vérification.
- Les deux modes ne diffèrent que par le **déclencheur** (la principale / tout élément, dans les deux cas d'origine `User` ou `Requested`) et la **condition de fermeture** (`closePolicy`) ; `never` remet le dossier au repos, sans rien fermer, quand plus aucun déclencheur ne tourne.
- Origine `Requested` : processus lancé par « Ouvrir le dossier » (la principale, ou le premier élément d'un groupe). Il déclenche comme une ouverture par l'utilisateur, mais se ferme comme ce qu'App Linker a ouvert. « Fermer le dossier » ferme tout ce qu'App Linker a ouvert, principale comprise, sauf ce que requiert un autre dossier actif. Ces actions sont ignorées pendant la suspension. Rouvrir un dossier pendant sa fermeture (déclencheur relancé, ou « Ouvrir ») le réactive à la fin de celle-ci (#128). « Ouvrir » un dossier dont le déclencheur tourne déjà, lancé par App Linker pour un autre dossier, fait passer ce déclencheur en origine `Requested` : le dossier garde ainsi un déclencheur à la réconciliation (#139).
- Déterministe : les échéances de dossiers sont traitées dans l'ordre de la configuration.
- Scénarios : `crates/core/tests/engine_*.rs` (banc commun `tests/common`).

## Scénarios de référence
- Dofus → Map Traveller (mode Principal, `withMain`), multicompte 2 clients : fermer le 1er ne fait rien, fermer le 2e ferme Map Traveller.
- Principal app1 → {app2, lien1 (Firefox), lien2 (Firefox), lien3 (Chrome)} : ouvrir app1 lance app2, **une** fenêtre Firefox à 2 onglets et **une** fenêtre Chrome à 1 onglet ; fermer app1 ferme app2 (et la fenêtre de liens si l'option est active).
- Groupe {A, B, C}, `anyApp` : ouvrir B lance A et C ; fermer **n'importe laquelle** (A, B ou C) ferme les deux autres, sans boucle.
- Groupe {A, B, C}, `lastTrigger` : ouvrir B lance A et C ; fermer A ne fait rien ; fermer B ferme A et C.
- App X dans Groupe F1 {X, Y} et Principal F2 (X → Z) : ouvrir X lance Y et Z ; fermer X ferme Y et Z ; Y reste si un autre dossier actif la requiert.
