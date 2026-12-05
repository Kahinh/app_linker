---
name: perf-budget
description: Budgets de consommation d'App Linker, méthode de mesure sur Windows et anti-patterns à proscrire. À charger pour concevoir, relire ou mesurer tout code résident (moteur, tray, UI, mise à jour).
---

# Budget de performance

## Budgets (validés en V0.6 : [rapport](../../../docs/bench/v0.6.md))

| Mesure | Au repos (tray seul) | UI ouverte | Après fermeture UI |
|---|---|---|---|
| CPU moyen sur 10 min | < 0,1 % (normalisé tous cœurs) | — | < 0,1 % |
| RAM privée cumulée (tous processus App Linker + WebView) | < 20 Mo, idéal < 10 Mo | ≈ 90 Mo mesurés (hôte + 5 WebView2, runner CI sans GPU), à ne pas dépasser sans raison | revenue au niveau repos ± 1 Mo |
| Réveils / s | ≈ 0 | — | ≈ 0 |
| Disque | 0 écriture hors modification de config / log d'événement | — | 0 |
| Réseau | 0 hors vérif de mise à jour (≤ 1 / 24 h) | — | 0 |
| Latence de réaction | < 1 s après start/stop du déclencheur (197 ms médiane, 290 ms p95 : apps liées lancées après la fenêtre de la principale, banc V0.6) | — | — |
| Ouverture UI (à chaud) | < 500 ms (426 ms en CI ; ≈ 6 s au tout premier démarrage de WebView2) | — | — |
| Mini-menu (#174) | affiché < 50 ms après le clic (16 ms médiane, 20 ms p95 en CI ; 6,5 ms de processeur par ouverture) ; aucune fuite GDI/USER sur 200 ouvertures ; 0 ms de processeur une fois fermé | — | — |
| Taille de `applinker.exe` | ≤ 640 Ko (587 Ko estimés en 1.0.0-rc.3) | — | — |

## Règles de conception
- **Événements, pas polling.** Si un fallback de polling est inévitable : adaptatif, lent (≥ 5 s), désactivé quand aucun dossier n'est actif.
- **Attente sur handles** des processus suivis plutôt que re-scan.
- **Filtrer tôt** : ignorer immédiatement les processus non référencés par la config (comparaison sur nom d'image d'abord, chemin ensuite).
- **Un seul thread de logique** + threads OS strictement nécessaires ; pas de runtime async multi-thread au repos.
- **UI détruite** à la fermeture (WebView comprise), pas masquée.
- **Logs** : bufferisés, niveau `info` sobre, rien au repos.
- **Dépendances** : features par défaut désactivées, pas de crate/package lourd pour un besoin trivial.
- **Profil release** : LTO, `codegen-units = 1`, `strip`, `panic = "abort"`, `opt-level` "s" ou 3 selon mesure.
- Envisager EcoQoS (`SetProcessInformation` / `ProcessPowerThrottling`) et une priorité basse en arrière-plan.

## Anti-patterns (bloquants en revue)
`loop { sleep }`, timers « au cas où », `std::process::Command` dans le résident (utiliser `platform::spawn`), `to_uppercase`/`is_alphabetic` (tables Unicode) pour de l'affichage, `clone()` dans les chemins chauds sans raison, collections non bornées, handles non fermés, WebView gardée en vie, flush disque synchrone par événement, requêtes réseau au démarrage non différées.

## Mesurer (Windows)
- **Rapide** : Gestionnaire des tâches → Détails, colonnes « Mémoire (jeu de travail privé) », « Processeur », « Handles », « Threads ».
- **Résident au repos** : `pwsh tools/measure-idle.ps1 -Exe target/release/applinker.exe -Seconds 600` (60 s en CI à chaque PR). Mesures V0.6 : CPU 0,000 %, RAM privée 1,9 Mo, working set 2,2 Mo.
- **Banc complet** : workflow « Banc de validation » (`bench.yml`) : repos 10 min + `tools/bench-cycles.ps1` (100 cycles, partage, multicompte, fuites) ; rapport de référence `docs/bench/v0.6.md`.
- **Mini-menu** : `pwsh tools/bench-flyout.ps1 -Exe … -FakeApp …` (dans le banc de validation) — délai d'affichage, processeur par ouverture, objets GDI/USER, retour au repos.
- **Taille, fonction par fonction** (sans Windows) : `cargo rustc --release -p applinker --bin applinker --target x86_64-pc-windows-msvc --config 'target.x86_64-pc-windows-msvc.linker="true"' -- --emit=obj,link`, puis `llvm-size -A` / `llvm-objdump -h -t` sur `target/x86_64-pc-windows-msvc/release/deps/applinker.o` (objet LTO final ; l'exe pèse ≈ 16 Ko de plus). Exemple de gain : `std::process::Command` coûtait 32 Ko, remplacé par `platform::spawn`.
- **Interface** : `pwsh tools/measure-ui.ps1 -Exe …\applinker-ui.exe` — temps d'ouverture, RAM hôte + WebView2, absence de processus résiduels après fermeture (exécuté en CI).
- **Profilage** : Windows Performance Recorder (`wpr -start CPU`) + WPA ; Process Explorer pour les handles.
- **Fuites** : 100 cycles start/stop (`bench-cycles.ps1`), comparer handles et RAM après échauffement et à la fin.
- **Taille** : `applinker.exe` ≤ 640 Ko (relevé de 512 Ko en décembre 2026, à la demande du porteur, pour laisser de la place aux fonctions de la V1.0 ; ~510 Ko à ce moment). La taille reste un indicateur secondaire : la RAM privée et le CPU au repos priment. Garder les réflexes : icônes compactées par `tools/png-pack.js`, pas de `sort`/`sort_by` dans le résident (le tri stable coûte ~3,5 Ko), pas de dépendance lourde.
- Toujours documenter : machine, Windows build, méthode, moyenne **et** pic.
