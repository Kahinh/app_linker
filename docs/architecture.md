# Architecture cible

> Document vivant. Décisions : [ADR 0001](adr/0001-architecture.md). Deux processus : **résident `applinker.exe`** (Rust + Win32, tray natif) et **interface `applinker-ui.exe`** (Tauri 2 + Svelte 5) lancée à la demande et terminée à la fermeture, reliés par un pipe nommé.

## Vue d'ensemble

```mermaid
flowchart LR
  subgraph OS[Windows]
    P[(Processus)]
    REG[(HKCU Run)]
    FS[(LocalAppData)]
    NET[(GitHub Releases)]
  end

  PM[ProcessMonitor] -- ProcessStarted / Exited --> Q{{File d'événements}}
  TRAY[Tray] -- Suspend / Resume / Open --> Q
  UI[UI éphémère] -- commandes --> Q
  CFG[ConfigStore] -- ConfigChanged --> Q
  Q --> RE[RuleEngine<br/>pur]
  RE -- Launch / Close / OpenUrl / Notify --> PC[ProcessController]
  PC --> P
  P --> PM
  CFG --> FS
  AUTO[Autostart] --> REG
  UPD[Updater] --> NET
```

## Modules

| Module | Responsabilité | Effets |
|---|---|---|
| `domain` (modèle + RuleEngine) | Sémantique dossiers/modes ; `(état, événement, t) → (état, commandes)` | **Aucun** |
| `platform::process_monitor` | Détection start/stop, suivi par handle, snapshot de réconciliation | Win32 |
| `platform::process_controller` | Lancer, fermer proprement, ouvrir une URL, vérifier l'identité | Win32 |
| `platform::autostart` | Entrée HKCU Run, StartupApproved | Registre |
| `platform::power` | Veille/reprise, session → événement de réconciliation | Win32 |
| `config` | Lecture/écriture atomique, schéma versionné, migrations | Disque |
| `updater` | Vérification, téléchargement, vérification de signature, application | Réseau, disque |
| `tray` | Icône, menu, mini-menu dessiné en GDI (#174), états | Shell |
| `ui` | Processus séparé `applinker-ui.exe`, lancé à l'ouverture, terminé à la fermeture | WebView (hors résident) |
| `ipc` | Protocole résident ⇄ UI (pipe nommé restreint à l'utilisateur) | Pipe |
| `logging` | Journal borné, rotation | Disque |
| `app` | Composition root : boucle d'événements unique, câblage | — |

## Boucle d'événements
- Un seul thread consomme la file et appelle le RuleEngine ; les commandes sont exécutées par `ProcessController`, dont les résultats reviennent comme événements.
- Aucune transition concurrente ; aucun état partagé mutable hors de cette boucle.
- Au repos : thread bloqué sur la file, aucun timer armé (sauf anti-rebond ponctuel).

## Cycle de vie
1. Démarrage (`--background`) → instance unique → chargement config → snapshot → réconciliation → tray.
2. Ouverture UI → création de la fenêtre ; fermeture → destruction complète.
3. Quitter → arrêt de la boucle, libération des handles ; apps gérées laissées ouvertes.

## Sécurité
Aucune élévation, aucune injection, aucune lecture mémoire, aucune télémétrie. Seule requête réseau : vérification de mise à jour.
