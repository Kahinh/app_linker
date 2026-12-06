---
name: win32-process
description: Patterns Windows sûrs et sobres pour App Linker - détection des processus, suivi par handle, identité, lancement, fermeture propre, tray, instance unique, autostart HKCU, veille/reprise, liens web. À charger pour tout code ou revue touchant l'API Windows.
---

# Patterns Win32

> Les comportements d'apps atypiques (launchers, apps réduites dans le tray, Store/UWP, protocoles, instance unique) sont décrits dans le skill `app-compat`. Les lire avant toute conception de détection, lancement ou fermeture.

## Détection
- Évaluer (V0, #3) : WMI `Win32_ProcessStartTrace`/`StopTrace` (peut exiger l'élévation), `__InstanceCreationEvent WITHIN n` (polling WMI caché), ETW (souvent élévation), snapshot `CreateToolhelp32Snapshot`.
- Pour les processus **déjà identifiés** : `OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION)` puis `RegisterWaitForSingleObject` / `WaitForMultipleObjects` → fin détectée sans polling.
- Chemin image : `QueryFullProcessImageNameW`. Date de création : `GetProcessTimes`.

## Apps installées (sélecteur, #68)
- Source principale : `shell:AppsFolder` (`SHGetKnownFolderItem(FOLDERID_AppsFolder)` puis énumération `IShellItem`) = la liste « Toutes les applications » du menu Démarrer, apps de bureau **et** Store (AUMID via `PKEY_AppUserModel_ID`), noms localisés.
- Compléments : raccourcis `.lnk` de `FOLDERID_Programs` et `FOLDERID_CommonPrograms` (cible, args, répertoire via `IShellLinkW`), clés `HKCU`/`HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall` (DisplayName, Publisher, InstallLocation, DisplayIcon), + 32 bits (`WOW6432Node`).
- Dédoublonner par cible résolue ; écarter désinstalleurs, aides, documentation, liens web.
- Icônes : `IShellItemImageFactory::GetImage` à la taille DPI, chargées seulement pour les lignes visibles.
- Énumérer à l'ouverture du sélecteur sur un thread d'arrière-plan, puis tout libérer à la fermeture : aucun cache résident.

## Identité (avant toute action)
`(pid, creation_time, image_path)` doit correspondre à l'instance enregistrée. Un PID seul n'est **jamais** suffisant (réutilisation des PID).

## Lancement
- `CreateProcessW` (ou `ShellExecuteExW` si besoin d'associations), répertoire de travail explicite, sans élévation. Si l'exe exige l'élévation (`ERROR_ELEVATION_REQUIRED`) → notifier, ne pas réessayer en boucle.
- Conserver le handle retourné pour le suivi ; fermer `hThread` immédiatement.
- Raccourcis `.lnk` : résoudre via `IShellLinkW` à l'ajout, stocker la cible.

## Fermeture
1. `EnumWindows` → fenêtres top-level visibles du PID → `PostMessageW(WM_CLOSE)`.
2. Attendre la fin sur le handle jusqu'à `closeDelay`.
3. `TerminateProcess` **uniquement** si `forceKill` est activé pour l'app (défaut) et l'instance ouverte par App Linker, jamais pendant qu'elle attend une réponse de l'utilisateur (`is_asking_user`).
4. Processus sans fenêtre : pas de fermeture propre possible → arrêt immédiat si `forceKill`, sinon rien.

## Tray et instance unique
- `Shell_NotifyIconW` (ou plugin tray de la stack), recréer l'icône sur le message `TaskbarCreated` (redémarrage d'Explorer).
- Instance unique : mutex nommé `Local\AppLinker.<guid>` ; la 2e instance signale la 1re (fenêtre message ou pipe nommé) puis quitte.

## Démarrage avec Windows
- `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` → `"<chemin>" --background`.
- Respecter `HKCU\...\Explorer\StartupApproved\Run` (désactivation par le Gestionnaire des tâches).
- Mettre à jour le chemin après mise à jour ; supprimer à la désinstallation.

## Veille, session
- `WM_POWERBROADCAST` (`PBT_APMRESUMEAUTOMATIC`) et `WTSRegisterSessionNotification` → déclencher une réconciliation.

## Liens web (Future)
- **Une seule fenêtre, plusieurs onglets.** Ne jamais boucler `ShellExecute` sur chaque URL (navigateur fermé → course au démarrage → plusieurs fenêtres).
- Résoudre le navigateur par défaut : `AssocQueryStringW(ASSOCSTR_EXECUTABLE, L"https")` (ou ProgId `UrlAssociations\https\UserChoice`).
- Lister les navigateurs installés (choix par lien) : clés `HKCU` et `HKLM\SOFTWARE\Clients\StartMenuInternet\*` (nom, icône `DefaultIcon`, commande `shell\open\command`) ; identifier la famille (Chromium, Firefox, autre) depuis l'exe.
- Regrouper les liens **par navigateur** et lancer **une commande par navigateur**.
- Familles connues → **une seule ligne de commande** avec toutes les URL :
  - Chromium (Edge, Chrome, Brave, Vivaldi, Opera) : `<exe> --new-window url1 url2 url3` → nouvelle fenêtre, un onglet par URL.
  - Firefox : `<exe> -new-window url1` puis `<exe> -new-tab url2` … (ou `<exe> url1 url2` pour la fenêtre courante).
- Navigateur inconnu → repli : ouvrir la 1re URL, attendre l'apparition d'une fenêtre du navigateur (délai borné), puis ouvrir les suivantes (onglets).
- Fenêtre dédiée : repérer la nouvelle fenêtre top-level du navigateur apparue après la commande (comparaison `EnumWindows` avant/après) pour pouvoir lui envoyer `WM_CLOSE` à la fermeture du dossier. Si l'identification est ambiguë → ne rien fermer.
- N'accepter que `http`/`https` par défaut ; protocoles personnalisés après confirmation ; refuser `file:`, `javascript:` ; passer les URL comme arguments correctement échappés.

## Fenêtre et affichage
- Process DPI awareness **Per-Monitor V2** (manifeste) ; icônes extraites à la bonne taille (`SHGetImageList` / `IShellItemImageFactory`), recalculées sur `WM_DPICHANGED`.
- Démarrer réduit : `STARTUPINFO.wShowWindow = SW_SHOWMINNOACTIVE` (respecté seulement par certaines apps — à documenter dans `app-compat`).
- Ne jamais voler le focus à l'utilisateur lors d'un lancement automatique (pas de `SetForegroundWindow`).

## Hygiène
- Tout handle a un propriétaire unique et est fermé (RAII / `Drop`).
- Toute erreur Win32 est convertie en erreur typée avec `GetLastError` journalisé.
