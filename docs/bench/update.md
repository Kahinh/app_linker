# Étude : installation et mise à jour automatique

> Issue #5. L'implémentation de la mise à jour automatique (#35) est **en attente** des clés de signature ; cette étude fixe le mécanisme pour que l'installation (V0.1/V0.5) soit compatible dès le départ.

## Contraintes
Installation **par utilisateur, sans admin** ; deux exécutables (résident + UI, voir `stack.md`) ; mise à jour silencieuse appliquée sans fermer les apps gérées ; signature vérifiée (R-U2) ; anti-rétrogradation (R-U3) ; une requête par jour au plus.

## Options

| Option | Per-user sans admin | Multi-exe | Delta | Signature des paquets | Verdict |
|---|---|---|---|---|---|
| `tauri-plugin-updater` | oui (NSIS) | pensé pour **une** app Tauri, pas pour un résident natif | non | ed25519 intégrée | ⚠️ inadapté au résident |
| MSIX + App Installer | oui | oui | oui | certificat **obligatoire** (coût, SmartScreen) ; bac à sable MSIX gênant pour `HKCU\Run` et l'observation de processus | ❌ |
| Squirrel.Windows | oui | oui | oui | non (HTTPS seulement) | ❌ projet en fin de vie |
| **Velopack** (successeur de Squirrel, SDK Rust `velopack`) | **oui**, dans `%LOCALAPPDATA%` | **oui** (n'importe quel binaire) | **oui** | HTTPS + Authenticode optionnel | ✅ + signature applicative |
| Maison (zip + script) | oui | oui | non | à écrire | ❌ coût de maintenance |

## Décision
- **Velopack** pour installer, mettre à jour (delta) et désinstaller, paquets publiés sur **GitHub Releases**.
- **Signature applicative ed25519 (format minisign)** du manifeste de version et des paquets, vérifiée par App Linker avec la **clé publique embarquée** avant d'appliquer quoi que ce soit (R-U2). Clé privée en secret GitHub Actions (R-U4) — **à fournir par le porteur du projet (#35)**.
- **Authenticode** (signature de code Windows) : souhaitable pour SmartScreen ; décision de coût reportée à #44.
- Emplacement : binaires gérés par Velopack dans `%LOCALAPPDATA%\AppLinker.App\current\`, données (configuration, journaux) dans `%LOCALAPPDATA%\AppLinker\`, hors du dossier que la désinstallation efface (#34). Les préversions portables (#54) utilisent **le même dossier de configuration**.
- Autostart : `HKCU\...\Run` pointe vers `AppLinker.App\current\applinker.exe`, chemin stable entre versions (le dossier `current` est conservé par Velopack) ; le résident le revérifie à chaque démarrage (#34).

## Cycle de mise à jour (pour #35)
1. 2 min après le démarrage puis toutes les 24 h : lecture du manifeste (une requête).
2. Version supérieure + signature valide → téléchargement en arrière-plan, priorité basse.
3. Application au prochain démarrage d'App Linker (ou bouton « Redémarrer maintenant ») ; les apps gérées restent ouvertes, l'état est reconstruit par réconciliation.
4. Échec → on reste sur la version courante, entrée dans « Activité ».

## Plateformes
- **Windows 11 et Windows 10 22H2 x64** : supportés (Windows 10 reste très répandu ; repli sans Mica).
- **ARM64** : binaire x64 émulé en V1 ; build natif ARM64 évalué après V1 (cible Rust `aarch64-pc-windows-msvc` disponible, WebView2 disponible).
