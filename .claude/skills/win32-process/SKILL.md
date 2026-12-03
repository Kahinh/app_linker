---
name: win32-process
description: Patterns Windows sûrs et sobres pour App Linker - détection des processus, suivi par handle, identité, lancement, fermeture propre, tray, instance unique, autostart HKCU, veille/reprise, liens web. À charger pour tout code ou revue touchant l'API Windows.
---

# Patterns Win32

## Détection
- Évaluer (V0, #3) : WMI `Win32_ProcessStartTrace`/`StopTrace` (peut exiger l'élévation), `__InstanceCreationEvent WITHIN n` (polling WMI caché), ETW (souvent élévation), snapshot `CreateToolhelp32Snapshot`.
- Pour les processus **déjà identifiés** : `OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION)` puis `RegisterWaitForSingleObject` / `WaitForMultipleObjects` → fin détectée sans polling.
- Chemin image : `QueryFullProcessImageNameW`. Date de création : `GetProcessTimes`.

## Identité (avant toute action)
`(pid, creation_time, image_path)` doit correspondre à l'instance enregistrée. Un PID seul n'est **jamais** suffisant (réutilisation des PID).

## Lancement
- `CreateProcessW` (ou `ShellExecuteExW` si besoin d'associations), répertoire de travail explicite, sans élévation. Si l'exe exige l'élévation (`ERROR_ELEVATION_REQUIRED`) → notifier, ne pas réessayer en boucle.
- Conserver le handle retourné pour le suivi ; fermer `hThread` immédiatement.
- Raccourcis `.lnk` : résoudre via `IShellLinkW` à l'ajout, stocker la cible.

## Fermeture
1. `EnumWindows` → fenêtres top-level visibles du PID → `PostMessageW(WM_CLOSE)`.
2. Attendre la fin sur le handle jusqu'à `closeDelay`.
3. `TerminateProcess` **uniquement** si `forceKill` est activé pour ce dossier.
4. Processus sans fenêtre : pas de fermeture propre possible → ne rien faire sauf `forceKill`.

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
- `ShellExecuteW(NULL, L"open", url, ...)` ; n'accepter que `http`/`https` par défaut ; protocoles personnalisés après confirmation ; refuser `file:`, `javascript:`.

## Hygiène
- Tout handle a un propriétaire unique et est fermé (RAII / `Drop`).
- Toute erreur Win32 est convertie en erreur typée avec `GetLastError` journalisé.
