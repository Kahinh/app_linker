# ADR 0002 — Mise à jour automatique

- **Statut** : accepté (direction validée par le porteur)
- **Date** : 2026-12-04
- **Issue** : #35 (étude `docs/bench/update.md`, règles R-U1…R-U4 de `docs/security.md`)

## Contexte
Attente du porteur : « j'ouvre le logiciel ; s'il y a une mise à jour, elle s'installe ». Velopack installe déjà App Linker (`tools/package.ps1`, étapes traitées par `crates/daemon/src/lifecycle.rs`, sans SDK). Contraintes : signature minisign obligatoire (R-U2), anti-rétrogradation (R-U3) ; le résident (≈ 527 Ko, budget 640 Ko) reste sans réseau ni activité périodique ; RAM < 20 Mo ; les apps gérées ne sont jamais fermées ; jamais d'application pendant un lancement ou une fermeture.

## Options considérées
| Option | Pour | Contre |
|---|---|---|
| SDK `velopack` dans le résident | un seul processus | `ureq` + rustls + ring + `zip` + `xml`… : plusieurs centaines de Ko, budget dépassé ; `windows` 0.62 en double dans l'espace de travail (`multiple-versions = "deny"`) |
| `tauri-plugin-updater` dans l'interface | signature minisign intégrée | n'installe que des installateurs NSIS/MSI : il faudrait abandonner Velopack, ses paquets et son installation par utilisateur |
| **SDK `velopack` dans `applinker-ui.exe`** + `minisign-verify` | même format et même `Update.exe` que l'installation ; `windows` 0.62 et la plupart des dépendances déjà présentes dans l'arbre de Tauri ; résident intact | +rustls/ring/webpki-roots dans l'interface (taille à mesurer) ; signature à brancher nous-mêmes |

## Décision
L'interface `applinker-ui.exe` porte la mise à jour avec le SDK `velopack` **1.3.39-g8d2844f** (préversion, choisie par le porteur : la 1.2.161 stable impose `zip` 8.6, visé par 8 alertes RustSec, corrigées dans `zip` 9 ; `vpk` est épinglé à la même version dans `tools/package.ps1`, car SDK et paquets doivent partager leur format) ; une source signée enveloppe `HttpSource` et vérifie `releases.win.json` avec la clé publique embarquée avant tout usage.

- **Source** : `https://github.com/kahinh/app_linker/releases/latest/download/`. `SignedSource::get_release_feed` télécharge `releases.win.json` et `releases.win.json.sig` (signature `tauri signer`, base64 d'une signature minisign prehashed), vérifie, puis désérialise ; les actifs sans `SHA256` ou dont le `FileName` contient un séparateur sont refusés. `download_updates` contrôle le SHA-256 de chaque paquet contre ce manifeste signé avant de l'installer : la confiance est chaînée.
- **Anti-rétrogradation** : `AllowVersionDowngrade = false` (Velopack ne propose qu'une version strictement supérieure au manifeste installé), plus une vérification explicite.
- **Déclencheur unique, sans aucun timer** : à chaque démarrage du résident (ouverture de session, ou lancement par l'utilisateur), il lance une fois `applinker-ui.exe --update` (sans fenêtre ni WebView). Un second déclencheur à l'ouverture de la fenêtre a été écarté : il ajoutait un redémarrage pendant que l'utilisateur consulte l'interface, pour un gain nul (« j'ouvre le logiciel, il se met à jour » est couvert par le démarrage).
- **Application** : uniquement si l'état du résident (`Request::State`) ne montre aucun dossier en transition. `wait_exit_then_apply_updates(silent, restart)` : `Update.exe` attend la sortie de l'interface, lance l'étape `--veloapp-obsolete` (le résident s'arrête proprement par `Request::Quit`, les apps gérées restent ouvertes), arrête les processus situés sous `%LOCALAPPDATA%\AppLinker.App` (seulement eux), remplace `current`, puis relance `applinker.exe` (avec `--background` en mode sans fenêtre ; sinon le résident rouvre l'interface). En cas d'échec, Velopack relance l'ancienne version.
- **Réglage** : `settings.checkForUpdates`, vrai par défaut, ajout facultatif **sans** incrément de `schemaVersion` (un incrément rendrait la configuration illisible pour la version précédente ; précédent : `launchOnStartupReconcile`).
- **Canal bêta** : reporté (`latest/download` ignore les préversions). Conséquence vécue en 1.0.0-rc.x : toutes les releases étant des préversions, `latest/download` répondait 404 et aucune installation ne se mettait à jour. Une installation en préversion ne reçoit donc que la version stable suivante ; on ne publie plus une préversion seule.
- **Recherche à la demande** : les Paramètres proposent « Rechercher une mise à jour » puis « Installer et redémarrer » (même source signée, mêmes garde-fous ; refus si un dossier se ferme). Action explicite de l'utilisateur : le redémarrage pendant qu'il consulte l'interface est voulu, et le résident la rouvre (`--open`).

## Conséquences
- Résident : quelques lignes (lancement unique, étape `Obsolete`, réouverture après redémarrage), aucun réseau, aucun réveil ; `crates/*` et `deny.toml` racine inchangés hors réglage.
- Interface : +`velopack`, +`minisign-verify` (MIT, sans dépendance) ; licence de `webpki-roots` (CDLA-Permissive-2.0) à autoriser dans `ui/src-tauri/deny.toml` ; taille de l'exe et pic mémoire du mode `--update` à mesurer (cible < 10 Mo, quelques secondes).
- Le résident disparaît quelques secondes pendant l'application : un déclencheur ouvert à ce moment n'est vu qu'en réconciliation (marqué `User`).
- Racines TLS embarquées (webpki-roots) : un proxy d'entreprise qui intercepte TLS fait échouer la vérification ; échec silencieux, version courante conservée.
- `docs/codegraph.md` : nouveau module `ui::update` ; graphe des crates inchangé.
