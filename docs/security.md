# Modèle de menace et règles de sécurité

> Issue #51. Référence de l'agent `security-auditor`. Chaque règle `R-x` est vérifiable en revue.

## Périmètre
App Linker s'exécute **dans la session de l'utilisateur, sans élévation**. Il lit et écrit `%LOCALAPPDATA%\AppLinker\`, lance et ferme des processus de l'utilisateur, ouvre des URL et (plus tard) télécharge ses mises à jour.

## Actifs
| Actif | Pourquoi il compte |
|---|---|
| Processus de l'utilisateur | Une fermeture à tort = perte de travail non enregistré |
| Configuration | Décide de ce qui est lancé |
| Binaire et mécanisme de mise à jour | Point d'entrée privilégié pour exécuter du code au démarrage de Windows |
| Clé de signature des mises à jour | Sa fuite permet de distribuer un faux App Linker |
| Logs | Contiennent des chemins et noms d'apps (vie privée) |

## Attaquants plausibles et hors périmètre
- **Programme local non élevé** (même utilisateur) : peut déjà lancer ce qu'il veut. App Linker ne doit simplement **pas lui donner plus** (pas d'élévation, pas de canal ouvert à d'autres sessions).
- **Réseau** (attaquant sur le chemin, faux serveur) : cible la mise à jour.
- **Contributeur / CI** : PR malveillante visant les secrets.
- *Hors périmètre* : administrateur local ou malware déjà élevé (contrôle total de la machine).

## Règles

### Processus
- **R-P1** Toute action sur un processus vérifie `(pid, creation_time, image_path)` juste avant l'action.
- **R-P2** `TerminateProcess` uniquement si `forceKill` est activé pour l'app (par défaut depuis 1.0.1, désactivable, #182) **et** l'instance est d'origine `AppLinker` **et** elle n'attend pas de réponse de l'utilisateur (boîte de dialogue visible ou fenêtre principale désactivée).
- **R-P3** Jamais d'élévation, de `runas`, d'injection, de lecture mémoire, de hook global de clavier/souris.
- **R-P4** `CreateProcessW` reçoit un `lpApplicationName` explicite et une ligne de commande construite par un échappement conforme aux règles de `CommandLineToArgvW` ; jamais de concaténation brute ni de passage par `cmd.exe`. Un script `.bat`/`.cmd` (que Windows confie à `cmd.exe`) n'accepte aucun argument (classe « BatBadBut », #141).
- **R-P5** Après expansion des variables, l'exe et le dossier de départ doivent être enracinés (`C:\…`, `\\serveur\…`), sinon le lancement est refusé ; un AUMID se limite à `[A-Za-z0-9._!-]`, sans `..` (#141).

### Configuration
- **R-C1** Fichier dans le profil utilisateur, ACL héritées (lisible par l'utilisateur seul).
- **R-C2** Parseur strict : fichier de 1 Mo au plus (`MAX_CONFIG_BYTES`), types et tailles bornés, chemins absolus exigés, champs inconnus conservés mais ignorés.
- **R-C3** Une config ne peut rien déclencher au **chargement** : les lancements n'ont lieu que sur événement utilisateur (réconciliation sans lancement, spec §6).
- **R-C4** Import (Future) : prévisualisation de tout ce qui sera lancé avant enregistrement.

### IPC entre le service résident et l'interface
- **R-I1** Canal local limité à l'utilisateur courant (pipe nommé avec descripteur de sécurité restreint au SID de l'utilisateur, `PIPE_REJECT_REMOTE_CLIENTS`).
- **R-I2** Messages typés et bornés en taille ; toute commande invalide est rejetée et journalisée.
- **R-I3** Une connexion à la fois : un client muet plus de 5 s est déconnecté. Si le nom du pipe est pris (par un autre compte) ou si le pipe échoue, le résident le recrée à la sortie de veille et au déverrouillage, et l'interface affiche « App Linker ne répond pas » (#141).

### Liens web (Future)
- **R-L1** Schémas `http`/`https` par défaut ; protocoles personnalisés sur confirmation ; `file:`, `javascript:`, `data:`, `vbscript:`, `search(-ms):`, `shell:`, `hcp:`, `mk:`, `its:`, `ms-its:` et `ms-*` refusés, sauf `ms-settings:` et `ms-windows-store:` (`validate::is_allowed_uri`, audit #128).
- **R-L2** URL passées au navigateur comme arguments échappés (`CreateProcessW`, après `--` pour Chromium), jamais interprétées par un shell ; un protocole d'app passe par `ShellExecuteExW` après la vérification R-L1 (`platform::links`, `windows::browsers`, #46).

### Mise à jour (#35, [ADR 0002](adr/0002-mise-a-jour.md))
- **R-U1** HTTPS uniquement, hôte fixé (GitHub Releases).
- **R-U2** Signature vérifiée avec la clé publique **embarquée** avant toute écriture d'exécutable.
- **R-U3** Refus de toute version inférieure ou égale (anti-rétrogradation).
- **R-U4** Clé privée uniquement en secret GitHub Actions (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), utilisée seulement par le workflow de release déclenché sur tag ; à blanc (PR), une clé jetable est générée. Ce qui est signé : `releases.win.json`, qui porte le SHA-256 de chaque paquet.
- **Rotation de la clé** (fuite ou perte) : générer une nouvelle paire (`npx tauri signer generate -w applinker.key`) ; remplacer la clé publique embarquée dans l'interface et publier une version **signée avec l'ancienne clé** qui l'embarque ; remplacer ensuite les deux secrets. Les versions suivantes sont signées avec la nouvelle clé. En cas de fuite, les installations qui n'ont pas pris la version de transition doivent être réinstallées à la main depuis la page des releases.

### CI / dépôt
- **R-G1** `permissions:` minimales par workflow (`contents: read` par défaut).
- **R-G2** Actions tierces épinglées par SHA de commit.
- **R-G3** Aucun secret accessible aux workflows déclenchés par des PR de forks (`pull_request`, jamais `pull_request_target` avec checkout du code de la PR).

- **R-C5** L'interface ne sonde jamais un chemin réseau (`\\serveur\…`) sans action de l'utilisateur : ni icône, ni vérification de présence (connexion SMB, empreinte NTLM, #141).

### Confidentialité
- **R-V1** Aucune télémétrie. Seule requête réseau : la vérification de mise à jour (une fois au démarrage d'App Linker ; désactivable).
- **R-V2** Logs et rapports de plantage locaux et bornés (`logs\crash-*.txt`, 5 au plus) ; le diagnostic exportable (#64) est un fichier que l'utilisateur enregistre et transmet lui-même, par défaut nom d'utilisateur masqué dans les chemins, arguments des apps et requêtes/fragments d'URI masqués dans la configuration jointe (#141).

## Revue
Toute PR touchant `ProcessController`, `ConfigStore`, l'IPC, l'Updater, les liens ou `.github/workflows` passe par l'agent `security-auditor`, qui cite les règles `R-x` concernées.
