# Compatibilité des apps réelles

> Issue #50. Inventaire de référence des comportements d'apps courantes et de la stratégie **générique** d'App Linker pour chacun. Les comportements notés « à confirmer » restent à vérifier sur les apps réelles ; la stratégie générique est couverte par les tests listés en fin de page (#56).

## Principes retenus
1. **Aucun code spécifique à une app.** Chaque cas se règle avec les options génériques du modèle (`docs/spec.md` §2).
2. **Lancer ≠ surveiller** : `launch` (exe/uri/aumid) et `detect` (noms d'image) sont distincts.
3. **Fenêtre de grâce** (défaut 30 s) : la sortie de l'exe lancé n'est un échec que si aucune signature n'apparaît dans ce délai.
4. **Fermeture propre impossible** → `forceKill` par app, actif par défaut depuis 1.0.1 (#182), désactivable, et jamais sur une instance d'origine `User` ni sur une app qui pose une question.
5. **Assistant « Détecter automatiquement »** : lance l'app une fois, observe pendant 30 s les nouveaux processus *descendants ou créés juste après*, propose la signature la plus probable (fenêtre visible, durée de vie la plus longue).

## Inventaire

| App (type) | Lancement | Processus final | `WM_CLOSE` | Stratégie |
|---|---|---|---|---|
| Ankama Launcher (launcher) | `Ankama Launcher.exe` | même, + jeux enfants | se réduit dans le tray *(à confirmer)* | Suivi direct du launcher ; `canCloseGracefully=false` proposé |
| Dofus (jeu via launcher) | via launcher, ou exe direct | `Dofus.exe` | ferme la fenêtre | Détection par nom d'image ; multicompte = N instances |
| Steam (launcher) | `steam.exe` | `steam.exe` + `steamwebhelper.exe` ×N | se réduit dans le tray | Racine = `steam.exe` ; fermeture propre impossible |
| Jeu Steam | `steam://rungameid/<id>` | exe du jeu | variable | `launch.uri` + `detect` obligatoire |
| Discord (Squirrel) | `Update.exe --processStart Discord.exe` | `Discord.exe` ×N | se réduit dans le tray | `detect=[Discord.exe]`, grâce, `canCloseGracefully=false` |
| Microsoft Teams (MSIX) | AUMID | `ms-teams.exe` | se réduit dans le tray | `launch.aumid` |
| Spotify (Store ou bureau) | AUMID ou exe | `Spotify.exe` ×N | se réduit selon réglage | Racine = processus sans parent `Spotify.exe` |
| OBS Studio | `obs64.exe` (cwd requis) | `obs64.exe` | ferme (peut demander confirmation) | `workingDir` = dossier de l'exe (rempli automatiquement) |
| Stream Deck | `StreamDeck.exe` | idem | se réduit dans le tray | `canCloseGracefully=false` |
| Chrome / Edge / Brave | exe | ×N (multi-processus) | ferme la fenêtre ciblée | Instance racine ; hand-off si déjà ouvert |
| Firefox | exe | ×N | ferme la fenêtre ciblée | Idem ; `-new-window` pour les liens |
| VS Code | `Code.exe` | ×N, hand-off à l'instance existante | ferme | Sortie rapide ≠ crash (grâce) |
| Notepad++ / VLC | exe | même | ferme | Cas simple |
| Outils admin (ex. MSI Afterburner) | exe | même, **élevé** | `OpenProcess` refusé | Détection par nom seulement ; état « nécessite admin », jamais de fermeture |
| Jeux avec anti-triche | exe | lanceur + jeu protégé | variable | Lecture limitée au nom d'image ; aucune interaction avec le processus protégé |
| App à dossier versionné (`app-1.2.3\`) | exe | même | ferme | `matchByName=true` |

## Décision Store / UWP
**Inclus dès la V1** : lancement par AUMID (`IApplicationActivationManager::ActivateApplication`), détection par nom d'image. Le sélecteur d'apps (#68) fournit l'AUMID depuis `shell:AppsFolder`.

## Énumération des apps installées (pour #68)
Sources croisées : `shell:AppsFolder` (référence), raccourcis `Programs` (utilisateur + commun), clés `Uninstall`. Chaque entrée produit `launch` + `detect` par défaut ; une entrée identifiée comme launcher (connue par son schéma `Update.exe --processStart` ou après « Détecter automatiquement ») reçoit sa signature dédiée.

## Scénarios de test (V0.2, #56)

| Cas | Comportement d'App Linker | Test |
|---|---|---|
| C1 launcher qui quitte vite | Sortie du launcher ignorée ; l'app détectée dans la grâce est attribuée à App Linker | `engine_main::s13_launcher_hands_off_within_grace_window` |
| C2 réduit dans le tray | Sans fenêtre visible : arrêtée tout de suite (`forceKill` par défaut, #182) ; arrêt désactivé : l'app reste ouverte et le journal le dit | `engine_main::an_app_opened_by_app_linker_is_stopped_if_it_does_not_close_by_default`, `engine_main::tray_app_without_force_kill_is_only_asked_to_close`, `CloseOutcome::NoWindow` |
| C3 hand-off | Une app déjà ouverte n'est pas relancée ni fermée | `engine_main::s5_app_opened_by_user_is_left_alone` |
| C4 multi-processus | L'instantané ne rend que la racine (parent d'un autre nom) | `platform::tree` |
| C5 élevé | Jamais d'élévation ; raison remontée après les tentatives | `engine_main::elevation_is_never_requested_and_the_reason_is_reported` |
| C6 introuvable | Tentatives plafonnées puis signalement | `engine_main::s12_failed_launch_is_retried_then_reported` |
| C7 URI | `detect` obligatoire ; instantané peu avant la fin de la grâce pour attribuer l'app même si sa fenêtre n'a pas été vue | `model::shell_launched_apps_need_a_detection_signature`, `resident_tests::shell_launched_app_is_found_before_grace_ends_and_closed`, `engine_main::protocol_launch_is_attributed_when_the_game_appears_late` |
| C8 AUMID | Idem C7 ; la fenêtre appartient à `ApplicationFrameHost`, d'où le filet de sécurité (60 s) pour les ouvertures par l'utilisateur | `resident_tests::store_apps_need_the_safety_net` |
| Dossier versionné | `matchByName` | `engine_main::versioned_folder_is_followed_by_image_name` |

## Options de lancement (V0.3, #57)
- **Ordre et délai** : éléments lancés dans l'ordre du dossier, chacun après son `launchDelayMs` ; un lancement différé est annulé si le déclencheur se ferme entre-temps.
- **Sans vol de focus** : App Linker demande toujours une première fenêtre non activée (`SW_SHOWNOACTIVATE`, ou `SW_SHOWMINNOACTIVE` avec `startMinimized`). Windows refuse de toute façon le premier plan à un processus lancé depuis l'arrière-plan.
- **« Démarrer réduit » ignoré** par les apps qui fixent elles-mêmes l'état de leur fenêtre, en général parce qu'elles restaurent la dernière position : apps Electron (Discord, Slack, Teams), Steam, la plupart des jeux plein écran, les apps Store (activées par le shell, qui ne transmet pas l'état). Les launchers transmettent rarement l'état à l'app finale. Pour Discord, préférer son option « Démarrer réduit », ou l'argument `--start-minimized` quand l'app le propose.
- **Fenêtre « Masquée »** (placement d'un dossier) : la fenêtre principale est cachée à son apparition puis une seconde fois 1,5 s plus tard, pour les apps qui se réaffichent en s'ouvrant. Réservé aux apps qui ont une icône dans la zone de notification (outils compagnons, messageries) : c'est par elle que l'utilisateur la retrouve. Une app qui suit elle-même sa visibilité peut demander deux clics sur son icône la première fois.
