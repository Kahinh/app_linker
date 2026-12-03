# Étude : quelle technologie pour App Linker ?

> Issue #4. Ordres de grandeur issus de mesures publiques et de l'expérience courante de ces stacks ; à confirmer par le benchmark de #38. La décision repose surtout sur une **architecture** qui rend la question de l'UI presque indépendante de la conso au repos.

## Le constat qui change tout
Le coût au repos d'App Linker, c'est **le processus résident**. L'interface n'est ouverte que quelques minutes par semaine. Si l'UI vit dans un **processus séparé, lancé à la demande et qui se termine à la fermeture**, on peut choisir pour l'UI la technologie la plus belle et la plus productive sans payer au repos.

## Options

| Option | RAM privée au repos (tray seul) | UI ouverte | Design moderne | Productivité UI | Binaire |
|---|---|---|---|---|---|
| A. Tauri 2 monolithique (tray + WebView dans le même processus) | ~10–20 Mo (runtime tao/wry chargé) ; risque de processus WebView2 résiduels | +80–150 Mo (WebView2) | ★★★ | ★★★ | ~5–10 Mo |
| B. Rust natif Win32 seul (UI Win32/egui/Slint) | **~1–3 Mo** | +5–30 Mo | ★ à ★★ (Fluent difficile à reproduire fidèlement) | ★ | ~1–3 Mo |
| C. C# .NET 8 AOT (WinForms/WinUI 3) | ~15–30 Mo | +30–80 Mo | ★★ (WinUI 3) | ★★ | 10–40 Mo + Windows App SDK |
| **D. Deux processus : résident Rust natif + UI Tauri 2 à la demande** | **~1–3 Mo** | +80–150 Mo, **rendus intégralement** à la fermeture | ★★★ | ★★★ | ~1–3 Mo + ~5–10 Mo |
| E. Electron | 80–150 Mo permanent | — | ★★★ | ★★★ | 80+ Mo | 

## Décision : option D

- **`applinker.exe`** — résident, Rust + crate `windows` : surveillance, moteur de règles, lancement/fermeture, tray et menu **natifs** (`Shell_NotifyIcon` + `TrackPopupMenu`, rendu Windows 11), autostart. Aucune WebView, aucun runtime async.
- **`applinker-ui.exe`** — Tauri 2 + Svelte 5 + TypeScript, lancé quand on ouvre la fenêtre, **quitte** quand on la ferme. Composants maison basés sur `docs/design/tokens.json` (pas de grosse bibliothèque UI), effet Mica via `window-vibrancy`.
- **IPC** : pipe nommé local restreint à l'utilisateur (règles R-I1/R-I2), messages JSON typés partagés par un crate commun.

### Pourquoi pas A
Le runtime Tauri resterait chargé en permanence pour un tray, et la destruction propre de WebView2 sans quitter le processus est fragile. D obtient la même UI avec le coût au repos de B.

### Pourquoi pas B
Un design « Windows 11 premium » (Mica, typographie variable, animations, listes riches) coûte très cher en Win32 pur ou en toolkits immédiats, et le résultat reste moins fin.

### Coûts assumés de D
- Deux binaires et un protocole IPC à versionner (crate `ipc` partagé, numéro de version de protocole).
- Ouverture de la fenêtre : démarrage d'un processus + WebView2 (cible < 500 ms ; WebView2 est préinstallé sur Windows 10/11 à jour).
- Le menu du tray, natif, ne partage pas le code de l'UI : il reste volontairement minimal.

## Mesures à réaliser (#38)
Repos 10 min (résident seul), ouverture/fermeture de l'UI ×20 (RAM revenue au niveau repos ± 1 Mo, aucun `msedgewebview2.exe` résiduel), temps d'ouverture de l'UI, taille des binaires.
