# App Linker — préversion nightly

Build portable publié à chaque modification de `main`, pour l'utiliser au quotidien en attendant l'installateur et la mise à jour automatique (V0.5). **Non signé** : Windows SmartScreen peut demander une confirmation (« Informations complémentaires › Exécuter quand même »).

## Installer

L'interface (`applinker-ui.exe`) utilise WebView2, présent sur Windows 11 et sur Windows 10 à jour.


1. Télécharger `applinker-nightly-win-x64.zip` depuis la release **nightly** : <https://github.com/Kahinh/app_linker/releases/tag/nightly>.
2. Extraire `applinker.exe` et `applinker-ui.exe` dans `%LOCALAPPDATA%\AppLinker\current\` (créer le dossier). C'est l'emplacement de la future version installée : la configuration (`%LOCALAPPDATA%\AppLinker\config\`) et les journaux (`…\logs\`) seront repris tels quels.
3. Lancer `applinker.exe`. L'icône apparaît dans la zone de notification et App Linker démarrera désormais avec Windows.

## Mettre à jour

1. Clic droit sur l'icône › **Quitter** (les apps ouvertes restent ouvertes).
2. Remplacer `applinker.exe` et `applinker-ui.exe` par ceux de la nouvelle archive.
3. Relancer `applinker.exe`.

La version et le commit sont écrits au démarrage dans `%LOCALAPPDATA%\AppLinker\logs\applinker.log`.

## Désinstaller

1. Clic droit sur l'icône › **Quitter**.
2. Supprimer le dossier `%LOCALAPPDATA%\AppLinker\` et la valeur `AppLinker` sous `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (ou la désactiver dans le Gestionnaire des tâches › Applications de démarrage).
