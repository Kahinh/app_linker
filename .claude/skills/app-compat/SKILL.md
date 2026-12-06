---
name: app-compat
description: Catalogue des comportements d'applications réelles qui cassent les hypothèses naïves (launchers, apps qui se réduisent dans le tray, Store/UWP, protocoles steam://, instance unique, élévation) et stratégie App Linker pour chacun. À charger pour spécifier le modèle App, concevoir la détection/le lancement/la fermeture, ou diagnostiquer « ça ne marche pas avec telle app ».
---

# Compatibilité des applications réelles

Hypothèse naïve à **ne pas** faire : « l'exe que je lance = le processus que je surveille = celui que je ferme ».

## Modèle qui en découle
Une App a deux facettes distinctes (cf. `domain-model`) :
- **Cible de lancement** : exe + args + répertoire, *ou* URI/protocole (`steam://rungameid/…`), *ou* AUMID Store (`shell:AppsFolder\<AUMID>`).
- **Signature de détection** : un ou plusieurs noms/chemins d'image à surveiller (par défaut = l'exe de lancement).

## Catalogue

| Cas | Exemples typiques | Problème | Stratégie |
|---|---|---|---|
| **Launcher** | launchers d'éditeurs de jeux, `Update.exe --processStart` (Squirrel) | L'exe lancé quitte vite, le vrai processus a un autre nom | Signature de détection distincte ; fenêtre de grâce après lancement ; « Détecter le bon processus » (#117, livré) : l'interface relance l'app et observe 30 s au plus les nouveaux processus, fenêtrés d'abord, même éditeur ensuite |
| **Réduit dans le tray** | messageries, clients de jeux | `WM_CLOSE` masque la fenêtre, le processus reste | Fermeture propre impossible → arrêt (`forceKill`, actif par défaut pour ce qu'App Linker a ouvert, désactivable par app, #182) : tout de suite sans fenêtre visible |
| **Instance unique / hand-off** | navigateurs, éditeurs | Le processus lancé transmet à l'instance existante et quitte | Avant lancement : vérifier la signature ; ne pas considérer la sortie rapide comme un crash |
| **Store / UWP / MSIX** | apps du Microsoft Store | Pas d'exe lançable directement, chemin dans `WindowsApps` protégé | Lancer par AUMID (`IApplicationActivationManager` ou `explorer shell:AppsFolder\…`), détecter par nom d'image |
| **Protocole** | `steam://`, `discord://` | Le lanceur est un autre programme | Lancement via `ShellExecute`, signature de détection obligatoire |
| **Élévation requise** | outils système, certains jeux anti-triche | `ERROR_ELEVATION_REQUIRED`, `OpenProcess` refusé | Ne jamais élever silencieusement ; état « nécessite admin » dans l'UI ; détection limitée au nom d'image |
| **Multi-processus** | apps Electron/Chromium | Dizaines de processus du même nom | Compter l'instance racine (parent hors du groupe) ; fermer via la fenêtre principale |
| **Fenêtres techniques visibles** | apps Tauri (`Tao Thread Event Target`, `<identifiant>-sic`), overlays | Fenêtres 16 × 16 visibles et sans propriétaire, mais `WS_EX_TOOLWINDOW`/`WS_EX_NOACTIVATE` ; leur envoyer `WM_CLOSE` fige l'app | Fermeture et placement ne visent que les fenêtres d'app, règle de la barre des tâches (`windows/window.rs`, #180) |
| **Démarrage lent** | gros jeux, IDE | La fenêtre apparaît après plusieurs secondes | Fermeture propre attend une fenêtre ; délai configurable |
| **Exe déplacé / mis à jour** | apps avec dossier versionné (`app-1.2.3\`) | Le chemin change à chaque mise à jour | Signature par nom d'image + dossier parent générique ; alerte « introuvable » avec bouton « Localiser » |
| **Navigateur (liens)** | Edge, Chrome, Firefox | Un `ShellExecute` par URL ouvre plusieurs fenêtres si le navigateur démarre ; onglets non fermables individuellement | Une seule commande multi-URL dans une fenêtre dédiée ; fermeture de la fenêtre entière seulement sur option (voir `win32-process`) |
| **Choix dans le sélecteur** | Ankama Launcher vs Dofus | L'utilisateur choisit le launcher alors qu'il veut suivre le jeu (ou l'inverse) | Le sélecteur montre la source (« via Ankama Launcher ») et une note d'aide ; les deux choix restent valides |
| **Raccourci `.lnk`** | menu Démarrer | La cible peut être un launcher | Résoudre à l'ajout, conserver args et répertoire |

## Règle
Tout nouveau cas découvert est ajouté à ce tableau **et** donne un scénario de test (`test-engineer`). Aucune app n'a de code spécifique : uniquement des options génériques du modèle.
