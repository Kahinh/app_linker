# Étude : détecter le démarrage et l'arrêt des apps sans élévation

> Issue #3. Analyse fondée sur la documentation Microsoft et le comportement connu des API. Les chiffres sont des **ordres de grandeur à confirmer** par le benchmark Windows de #38 ; la décision ci-dessous est robuste à ces incertitudes.

## Contraintes
- Session utilisateur, **sans droits administrateur**.
- CPU au repos < 0,1 %, zéro réveil périodique si possible, réaction < 1 s.
- Les déclencheurs sont, en pratique, des **apps à fenêtre** lancées par l'utilisateur.

## Options étudiées

| Option | Élévation | Coût au repos | Latence | Verdict |
|---|---|---|---|---|
| WMI `Win32_ProcessStartTrace` / `StopTrace` | **Requise** (trace noyau) | faible | < 1 s | ❌ incompatible |
| WMI `__InstanceCreationEvent WITHIN n` sur `Win32_Process` | non | **polling caché** dans `WmiPrvSE.exe` (énumération complète toutes les n s) + process COM/WMI permanent | n s | ❌ coût et dépendance lourde |
| ETW, fournisseur noyau Process | **Requise** (ou groupe Performance Log Users) | faible | immédiate | ❌ incompatible |
| Polling `CreateToolhelp32Snapshot` | non | ~1–2 ms CPU par snapshot (~300 processus), réveil à chaque période | = période | ⚠️ acceptable seulement lent, en filet de sécurité |
| **Shell hook** `RegisterShellHookWindow` → `HSHELL_WINDOWCREATED` | non | **nul** : message uniquement quand une fenêtre de premier niveau apparaît | immédiate | ✅ détection principale |
| WinEvent `SetWinEventHook(EVENT_OBJECT_CREATE…)` hors contexte | non | événements très fréquents (chaque contrôle) | immédiate | ⚠️ trop bavard en permanence ; utile ponctuellement (placement #69) |
| **Attente sur handle** `OpenProcess(SYNCHRONIZE)` + `RegisterWaitForSingleObject` | non (sauf processus élevés) | **nul** (attente noyau du pool de threads) | immédiate | ✅ fin des processus suivis |

## Recommandation

1. **Démarrage** : fenêtre cachée enregistrée comme *shell hook*. À chaque `HSHELL_WINDOWCREATED` : `GetWindowThreadProcessId` → filtre immédiat sur le nom d'image (`QueryFullProcessImageNameW`) contre l'ensemble des signatures de la config (table de hachage) → événement `ProcessStarted` seulement si pertinent.
2. **Fin** : pour chaque instance pertinente, `OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION)` + `RegisterWaitForSingleObject(WT_EXECUTEONLYONCE)` → `ProcessExited`.
3. **Réconciliation** (snapshot Toolhelp) : au démarrage, à la reprise de veille (`WM_POWERBROADCAST`), au déverrouillage (`WTSRegisterSessionNotification`), à la reprise après suspension.
4. **Filet de sécurité** : snapshot toutes les **60 s** (timer coalescé, tolérance 10 s), **uniquement si au moins un dossier activé** référence une app *sans fenêtre au démarrage* (option `startsWithoutWindow`, ex. app lancée directement dans le tray) — sinon aucun timer.
5. **Processus élevés** : `OpenProcess` échoue → détection conservée via le snapshot, état « nécessite admin », jamais d'action.

### Pourquoi c'est sobre
- Au repos : un thread bloqué dans `GetMessage`, zéro timer (cas nominal), N attentes noyau sans coût CPU.
- Par fenêtre créée sur le bureau : ~quelques µs (lookup de PID, lecture du chemin, hachage).

## Limites connues
- Une app qui démarre sans **aucune** fenêtre de premier niveau n'est vue qu'au prochain snapshot (≤ 60 s) — d'où l'option `startsWithoutWindow` documentée dans l'UI.
- `RegisterShellHookWindow` exige une fenêtre de premier niveau (cachée), pas une fenêtre *message-only*.
- Après redémarrage d'Explorer, réenregistrer le hook (message `TaskbarCreated`).

## Mesures à réaliser (#38, runner/machine Windows)
- CPU et réveils au repos avec 5 dossiers activés, avec et sans filet de sécurité.
- Latence entre `CreateProcess` d'une app de test et `ProcessStarted` (cible < 100 ms).
- 100 cycles démarrage/arrêt : stabilité des handles.

## Références
- RegisterShellHookWindow : https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-registershellhookwindow
- RegisterWaitForSingleObject : https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-registerwaitforsingleobject
- Win32_ProcessStartTrace : https://learn.microsoft.com/previous-versions/windows/desktop/krnlprov/win32-processstarttrace
- CreateToolhelp32Snapshot : https://learn.microsoft.com/windows/win32/api/tlhelp32/nf-tlhelp32-createtoolhelp32snapshot
