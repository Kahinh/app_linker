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
| **Lien** *(Future)* | URL ouverte via le navigateur par défaut. Cible uniquement. |
| **Dossier** | Nom, mode, liste ordonnée d'éléments (apps, liens), options : `enabled`, `autoLaunch`, `autoClose`, `closeDelay`, `forceKill`. |
| **Instance** | Processus en cours correspondant à une App : PID + date de création + origine (`User` ou `AppLinker`). |

## Modes

**Mode 1 — Groupe** (symétrique)
- Une app du dossier démarrée **par l'utilisateur** → lancer les autres éléments non déjà ouverts.
- Fermeture (si `autoClose`) : quand plus aucune instance d'origine `User` du dossier n'est ouverte → fermer les instances d'origine `AppLinker` (sauf si un autre dossier actif en a besoin).

**Mode 2 — Principal** (asymétrique)
- Première instance de l'app principale → lancer les secondaires non ouvertes.
- Dernière instance de la principale fermée → fermer les secondaires d'origine `AppLinker`.
- Ouvrir une secondaire ne lance **jamais** la principale. La principale est forcément une App (pas un Lien).

## Invariants

1. **Déclencheurs** : seules les instances d'origine `User` déclenchent. Ce qu'App Linker lance ne déclenche rien → **pas de cascade par défaut**, donc pas de cycle possible.
2. **Pas de doublon** : jamais lancer une app déjà en cours (quelle que soit l'origine).
3. **Comptage de références** : une instance `AppLinker` reste ouverte tant qu'au moins un dossier actif la requiert.
4. **On ne ferme que ce qu'on a lancé** (sauf option explicite « gérer les apps déjà ouvertes »), après vérification PID + date de création + chemin.
5. **Fermeture manuelle respectée** : si l'utilisateur ferme une app lancée par App Linker, on ne la relance pas pendant cette activation.
6. **Anti-rebond** : un redémarrage rapide d'un déclencheur (fenêtre configurable) n'entraîne ni fermeture ni relance.
7. **Plafond de relances** : échec de lancement → au plus N tentatives, puis notification, jamais de boucle.
8. **Réconciliation** : au démarrage, à la reprise de veille et à la reprise après suspension, reconstruire l'état depuis un snapshot sans lancements en rafale.
9. **Liens** : ouverts une seule fois par activation du dossier ; jamais déclencheurs ; jamais fermés.
10. Quitter App Linker ne ferme pas les apps gérées (par défaut).
11. **Fenêtre de grâce au lancement** : une sortie rapide de l'exe lancé (launcher, hand-off d'instance unique) n'est pas un crash tant que la signature de détection apparaît dans le délai.
12. **Ordre et délai** : les éléments d'un dossier sont lancés dans l'ordre de la liste, avec un délai optionnel par élément.
13. **Action manuelle** : « Ouvrir le dossier » depuis l'UI/le tray se comporte comme un déclenchement utilisateur ; « Fermer le dossier » ne ferme que ce qu'App Linker a ouvert.

## Forme du RuleEngine

```
(état, événement, maintenant) -> (nouvel état, [commandes])
événements : ProcessStarted, ProcessExited, ConfigChanged, Suspend, Resume, Tick(debounce)
commandes  : Launch(app), Close(instance), OpenUrl(lien), Notify(...)
```
Fonction pure, déterministe, sans I/O ; les effets sont exécutés par `ProcessController`.

## Scénarios de référence
- Dofus → Map Traveller (mode Principal), multicompte 2 clients.
- Groupe {A, B, C} : ouvrir B lance A et C ; fermer B ferme A et C.
- App X dans Groupe F1 {X, Y} et Principal F2 (X → Z) : ouvrir X lance Y et Z ; fermer X ferme Y et Z ; Y reste si un autre dossier actif la requiert.
