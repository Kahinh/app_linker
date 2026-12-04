# Critères d'acceptation de la V1.0

> Issue #42. Chaque critère de l'epic #1 est relié à sa preuve : test automatique (et job de CI qui l'exécute), banc ou vérification manuelle. Un critère est **validé** quand sa preuve automatique est verte sur `main` et que la vérification manuelle, s'il y en a une, a été faite sur un vrai poste avant la publication (#44).

Légende des jobs : **Linux** = « Format, lint et tests (Linux) » ; **Windows** = « Lint, tests et build (Windows) » ; **Installateur** = « Installateur (Windows) » ; **Interface** = « Interface (Windows) » ; **Banc** = workflow « Banc de validation » ([rapport](bench/v0.6.md)).

| # | Critère | Preuve automatique | Vérification manuelle | État |
|---|---|---|---|---|
| 1 | Dofus démarre → Map Traveller démarre **une seule fois** (mode Principal) | `engine_main::s1_main_launches_linked_app_once` (Linux) ; `e2e_tests::main_app_drives_linked_app_end_to_end`, `app_with_a_window_closes_cleanly` (Windows, vrai résident) | Avec les vraies apps : ouvrir Dofus, Map Traveller s'ouvre une fois | ✅ automatique |
| 2 | Deux clients Dofus → une seule instance ; fermer le premier est sans effet ; fermer le dernier ferme proprement | `engine_main::s2_s3_multi_account_closes_after_last_client` (Linux) ; banc : deux principales un cycle sur deux, 100 cycles sans anomalie (Banc) | Deux comptes Dofus réels | ✅ automatique |
| 3 | Mode Groupe : n'importe quelle app du groupe ouvre les autres | `engine_group::s6_opening_any_item_launches_the_others`, `s7_closing_any_app_closes_the_others_once_without_loop`, `s8_s9_last_trigger_waits_for_the_apps_the_user_opened` (Linux) ; banc (Banc) | — | ✅ automatique |
| 4 | App partagée entre deux dossiers : pas de doublon, pas de fermeture prématurée | `engine_group::s11_app_required_by_another_active_folder_is_kept`, `an_app_wanted_by_two_folders_at_once_is_launched_once`, `shared_app_follows_the_last_folder_that_needs_it_cycle_after_cycle` (Linux) ; `engine_manual::closing_respects_apps_required_by_another_active_folder` (Linux) ; banc : comptage de références vérifié à chaque cycle (Banc) | — | ✅ automatique |
| 5 | Démarrage avec Windows silencieux ; désactivation effective | `autostart::entry_is_written_updated_and_removed` (Windows) ; `test-install.ps1` : entrée `HKCU\…\Run` posée vers `current\applinker.exe --background`, retirée à la désinstallation (Installateur) ; `--background` n'affiche rien (`crates/daemon/src/main.rs`) | Redémarrer Windows : aucune fenêtre, icône présente ; décocher « Démarrer avec Windows », redémarrer : App Linker ne démarre pas | ⏳ manuel avant #44 |
| 6 | Fermer l'interface → icône et surveillance actives ; Quitter → arrêt complet | Résident et interface sont deux processus (ADR 0001) ; `measure-ui.ps1` : l'interface fermée ne laisse aucun processus (Interface) ; `resident::tests::requests::quit_answers_then_stops_without_closing_apps` (Windows) ; `test-install.ps1` : arrêt du résident (Installateur) | Ouvrir puis fermer l'interface : l'icône reste, un dossier se déclenche encore ; menu › Quitter : plus de processus `applinker.exe` | ⏳ manuel avant #44 |
| 7 | Mise à jour automatique de N-1 vers N | Migrations de configuration N-1 → N et retour arrière : `crates/config/tests/store.rs` (Linux) ; installation et désinstallation réelles (Installateur) | — | ⛔ **bloqué par #35** (clés de signature en attente) |
| 8 | Aucune fermeture d'un processus non autorisé | `process::reused_pid_is_never_touched` (Windows) ; `engine_manual::closing_a_folder_never_touches_what_the_user_opened`, `engine_close::every_combination_of_mode_policy_and_scope` (Linux) ; `e2e_tests::app_refusing_to_close_is_left_open_without_force_kill`, `crashed_linked_app_is_neither_relaunched_nor_closed` (Windows) ; la réconciliation ne ferme jamais : `engine_main::wake_up_reconciliation_neither_closes_nor_relaunches` (Linux) | — | ✅ automatique |

## Vérification manuelle avant publication
Sur Windows 10 22H2 et Windows 11, sessions propres (#44), avec la version candidate installée par `Setup.exe` :
1. Critères 5 et 6 ci-dessus.
2. Protocole veille / verrouillage / deux comptes Windows de [bench/v0.6.md](bench/v0.6.md#veille-verrouillage-changement-dutilisateur).
3. `logs\applinker.log` sans erreur après ces étapes ; Paramètres › Exporter le diagnostic produit un zip lisible.
