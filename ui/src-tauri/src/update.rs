//! Mise à jour automatique (#35, ADR 0002) : « j'ouvre App Linker ; s'il y a une mise à jour,
//! elle s'installe ».
//!
//! Le résident lance `applinker-ui.exe --update` une fois à son démarrage : ce processus,
//! sans fenêtre ni WebView, cherche une version plus récente, la télécharge et la fait
//! appliquer par `Update.exe` (Velopack) une fois sorti, puis App Linker redémarre.
//! Les Paramètres proposent aussi de chercher et d'installer à la demande.
//! Confiance : le manifeste `releases.win.json` est refusé si sa signature minisign ne
//! correspond pas à la clé publique embarquée ; il porte le SHA-256 de chaque paquet, contrôlé
//! par Velopack avant toute installation.

use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::Duration;

use applinker_ipc::{Phase, Request, Response};
use base64::Engine as _;
use serde::Serialize;
use velopack::bundle::Manifest;
use velopack::sources::{HttpSource, UpdateSource};
use velopack::{
    Error, UpdateCheck, UpdateInfo, UpdateManager, UpdateOptions, VelopackAsset, VelopackAssetFeed,
};

/// Clé publique de signature des releases (minisign). Rotation : `docs/security.md`.
#[cfg(not(feature = "update-test-feed"))]
const PUBLIC_KEY: &str = "RWRPaY5t7iZtvVhFz/pMratxu8ZFrHmDV/jPcp65rb+BX7hcnqpE7Yfa";
/// HTTPS, hôte fixé (R-U1) : la dernière release publiée.
#[cfg(not(feature = "update-test-feed"))]
const FEED_URL: &str = "https://github.com/kahinh/app_linker/releases/latest/download/";

/// Essai N → N+1 de la CI (`tools/test-update.ps1`) : flux local signé par une clé jetable,
/// fournie à la compilation. Jamais dans une release (le workflow de release le vérifie).
#[cfg(feature = "update-test-feed")]
const PUBLIC_KEY: &str = env!("APPLINKER_UPDATE_TEST_KEY");
#[cfg(feature = "update-test-feed")]
const FEED_URL: &str = "http://127.0.0.1:8765/";

/// Identifiant du paquet Velopack (`tools/package.ps1`).
const PACKAGE_ID: &str = "AppLinker.App";
/// Argument du résident après une mise à jour lancée sans fenêtre : il repart en silence.
const RESTART_ARGS: [&str; 1] = ["--background"];
/// Argument du résident après une mise à jour demandée depuis l'interface : il la rouvre.
const REOPEN_ARGS: [&str; 1] = ["--open"];
/// Attente d'un dossier en cours de fermeture avant d'appliquer, puis abandon jusqu'au
/// prochain démarrage : jamais de redémarrage pendant une transition.
const BUSY_RETRIES: u32 = 10;
const BUSY_WAIT: Duration = Duration::from_secs(30);
const NETWORK_RETRY: Duration = Duration::from_secs(60);

/// Argument de ligne de commande du mode sans fenêtre.
pub const UPDATE_ARG: &str = "--update";

/// Vérifie que `data` est signé par `public_key`. `signature` est le contenu d'un fichier
/// `.sig` de `tauri signer` : le texte d'une signature minisign, encodé en base64.
pub fn verify(data: &[u8], signature: &str, public_key: &str) -> Result<(), String> {
    let text = base64::engine::general_purpose::STANDARD
        .decode(signature.trim())
        .map_err(|e| format!("signature illisible : {e}"))?;
    let text = String::from_utf8(text).map_err(|_| "signature illisible".to_owned())?;
    let signature = minisign_verify::Signature::decode(&text)
        .map_err(|e| format!("signature illisible : {e}"))?;
    let key = minisign_verify::PublicKey::from_base64(public_key)
        .map_err(|e| format!("clé publique illisible : {e}"))?;
    // Signatures « legacy » (sans prehash) refusées : `tauri signer` produit des prehash.
    key.verify(data, &signature, false)
        .map_err(|e| format!("signature invalide : {e}"))
}

/// Manifeste dont la signature a été vérifiée, réduit aux paquets d'App Linker dont le nom
/// est un simple nom de fichier et dont le SHA-256 est connu.
pub fn checked_feed(
    data: &[u8],
    signature: &str,
    public_key: &str,
) -> Result<VelopackAssetFeed, String> {
    verify(data, signature, public_key)?;
    let mut feed: VelopackAssetFeed =
        serde_json::from_slice(data).map_err(|e| format!("manifeste illisible : {e}"))?;
    feed.Assets.retain(is_acceptable);
    Ok(feed)
}

fn is_acceptable(asset: &VelopackAsset) -> bool {
    let name = &asset.FileName;
    asset.PackageId == PACKAGE_ID
        && !asset.SHA256.is_empty()
        && !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && !name.contains("..")
}

/// Un dossier en attente de fermeture ou en train de se fermer : un redémarrage du résident
/// lui ferait oublier ce qu'il reste à fermer.
pub fn is_busy(state: &applinker_ipc::State) -> bool {
    state
        .folders
        .iter()
        .any(|f| matches!(f.phase, Phase::PendingClose | Phase::Closing))
}

/// Source HTTP dont le manifeste n'est utilisé qu'après vérification de sa signature.
struct SignedSource {
    http: HttpSource,
}

impl SignedSource {
    fn download(&self, name: &str, dir: &Path) -> Result<Vec<u8>, Error> {
        let asset = VelopackAsset {
            FileName: name.to_owned(),
            ..VelopackAsset::default()
        };
        let file = dir.join(name);
        self.http.download_release_entry(&asset, &file, None)?;
        let data = std::fs::read(&file)?;
        // Fichier de travail : ne rien laisser derrière soi.
        let _ = std::fs::remove_file(&file);
        Ok(data)
    }
}

impl UpdateSource for SignedSource {
    fn get_release_feed(
        &self,
        channel: &str,
        _app: &Manifest,
        _staged: &str,
    ) -> Result<VelopackAssetFeed, Error> {
        let dir = std::env::temp_dir();
        let name = format!("releases.{channel}.json");
        let data = self.download(&name, &dir)?;
        let signature = self.download(&format!("{name}.sig"), &dir)?;
        let signature = String::from_utf8_lossy(&signature);
        checked_feed(&data, &signature, PUBLIC_KEY).map_err(Error::Other)
    }

    fn download_release_entry(
        &self,
        asset: &VelopackAsset,
        local_file: &Path,
        progress: Option<Sender<i16>>,
    ) -> Result<(), Error> {
        self.http
            .download_release_entry(asset, local_file, progress)
    }
}

/// Mode `--update` : cherche, télécharge et fait appliquer une mise à jour, puis rend la main
/// (le processus doit alors se terminer pour qu'`Update.exe` remplace les fichiers).
pub fn run_once() {
    let mut result = check_and_apply();
    // À l'ouverture de session, le réseau n'est pas toujours prêt : une seule nouvelle tentative.
    if matches!(result, Err(Error::Network(_))) {
        std::thread::sleep(NETWORK_RETRY);
        result = check_and_apply();
    }
    match result {
        Ok(Some(version)) => log::info!("mise à jour vers {version} : application à la sortie"),
        Ok(None) => log::info!("mise à jour : rien de nouveau"),
        // Hors installation (développement, copie portable) : rien à faire.
        Err(Error::NotInstalled(_)) => {}
        Err(e) => log::warn!("mise à jour : {e}"),
    }
}

fn check_and_apply() -> Result<Option<String>, Error> {
    let manager = manager()?;
    let Some(update) = find(&manager)? else {
        return Ok(None);
    };
    manager.download_updates(&update, None)?;
    if !wait_until_idle(BUSY_RETRIES) {
        log::info!(
            "mise à jour téléchargée, appliquée au prochain démarrage : dossier en fermeture"
        );
        return Ok(None);
    }
    let target = &update.TargetFullRelease;
    manager.wait_exit_then_apply_updates(target, true, true, RESTART_ARGS)?;
    Ok(Some(target.Version.clone()))
}

fn manager() -> Result<UpdateManager, Error> {
    let options = UpdateOptions {
        AllowVersionDowngrade: false,
        ExplicitChannel: None,
        MaximumDeltasBeforeFallback: 10,
    };
    let source = SignedSource {
        http: HttpSource::new(FEED_URL),
    };
    UpdateManager::new(source, Some(options), None)
}

/// Mise à jour proposée par le manifeste signé, si elle est strictement plus récente.
fn find(manager: &UpdateManager) -> Result<Option<Box<UpdateInfo>>, Error> {
    let UpdateCheck::UpdateAvailable(update) = manager.check_for_updates()? else {
        return Ok(None);
    };
    let target = &update.TargetFullRelease;
    // Anti-rétrogradation (R-U3) : Velopack ne propose déjà qu'une version supérieure.
    if update.IsDowngrade || !is_newer(&target.Version, &manager.get_current_version_as_string()) {
        return Err(Error::Other(format!("version {} refusée", target.Version)));
    }
    Ok(Some(update))
}

/// Résultat de « Rechercher une mise à jour », affiché dans les Paramètres.
#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    UpToDate,
    Available {
        version: String,
    },
    /// Hors installation (développement, copie portable) : rien à mettre à jour.
    NotInstalled,
    /// Réseau, manifeste ou signature : le détail est dans le journal.
    Failed,
}

/// Bouton « Rechercher une mise à jour » : même source signée que la recherche au démarrage.
#[tauri::command]
pub async fn check_update() -> Status {
    let found = tauri::async_runtime::spawn_blocking(|| manager().and_then(|m| find(&m)))
        .await
        .map_err(|e| Error::Other(e.to_string()));
    match found.and_then(|found| found) {
        Ok(Some(update)) => Status::Available {
            version: update.TargetFullRelease.Version,
        },
        Ok(None) => Status::UpToDate,
        Err(Error::NotInstalled(_)) => Status::NotInstalled,
        Err(e) => {
            log::warn!("recherche de mise à jour : {e}");
            Status::Failed
        }
    }
}

/// Échec de « Installer et redémarrer », traduit par l'interface.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallError {
    /// Un dossier se ferme : redémarrer maintenant lui ferait oublier ce qu'il reste à fermer.
    Busy,
    /// Plus rien à installer (déjà appliquée, ou retirée entre-temps).
    UpToDate,
    Failed,
}

/// « Installer et redémarrer » : télécharge, puis quitte l'interface pour qu'`Update.exe`
/// applique la mise à jour et relance App Linker, interface ouverte.
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle) -> Result<(), InstallError> {
    tauri::async_runtime::spawn_blocking(install)
        .await
        .map_err(|e| failed(Error::Other(e.to_string())))??;
    app.exit(0);
    Ok(())
}

fn install() -> Result<(), InstallError> {
    let manager = manager().map_err(failed)?;
    let update = find(&manager)
        .map_err(failed)?
        .ok_or(InstallError::UpToDate)?;
    manager.download_updates(&update, None).map_err(failed)?;
    // L'utilisateur attend devant la fenêtre : pas de longue attente, il réessaiera.
    if !wait_until_idle(0) {
        return Err(InstallError::Busy);
    }
    let target = &update.TargetFullRelease;
    manager
        .wait_exit_then_apply_updates(target, false, true, REOPEN_ARGS)
        .map_err(failed)?;
    log::info!(
        "mise à jour vers {} : application à la sortie",
        target.Version
    );
    Ok(())
}

fn failed(e: Error) -> InstallError {
    log::warn!("installation de la mise à jour : {e}");
    InstallError::Failed
}

/// `candidate` est strictement plus récente que `current` (SemVer).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (
        semver::Version::parse(candidate),
        semver::Version::parse(current),
    ) {
        (Ok(candidate), Ok(current)) => candidate > current,
        _ => false,
    }
}

/// Attend qu'aucun dossier ne soit en fermeture, en réessayant `retries` fois.
/// Un résident injoignable ne gêne pas.
fn wait_until_idle(retries: u32) -> bool {
    for attempt in 0..=retries {
        let busy = matches!(
            crate::resident::request(&Request::State),
            Ok(Response::State(state)) if is_busy(&state)
        );
        if !busy {
            return true;
        }
        if attempt < retries {
            std::thread::sleep(BUSY_WAIT);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Clé et signature jetables, produites par `tauri signer` (mot de passe « test »).
    const TEST_KEY: &str = "RWTBYjCAjF4VRhnEVfDxbVW93cfVljHnn8VM1rHDazwwo254t9hj+01I";
    const SIGNED: &[u8] = br#"{"Assets":[]}"#;
    const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUQllqQ0FqRjRWUmpWOUFPcTF6SXl5R1U2MFc5RnlnWk9JWlRPZ2Y5NGdxV1l3dnlJWmU3am0xT3NxS3V3WG5tK25tNVE0Ykt4dGJwdGdpblJ0MytZbkIxb05wbFNsQkFjPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk2Mzg0NTk1CWZpbGU6ZmVlZC5qc29uCnBRU3JCQWRRa3VoK3BmbUJKbWd4TGRlVUJkUGZmRmRwYzJXZkNSK21GTnB5UytXREF2aXZNSlBJeGxMR2VENDlDOGQ3bnZrWml6S0tkRE1Pdnl5OERnPT0K";

    #[test]
    fn only_a_manifest_signed_by_our_key_is_accepted() {
        assert_eq!(verify(SIGNED, SIGNATURE, TEST_KEY), Ok(()));
        assert!(
            verify(br#"{"Assets":[{}]}"#, SIGNATURE, TEST_KEY).is_err(),
            "altéré"
        );
        let other = "RWRPaY5t7iZtvVhFz/pMratxu8ZFrHmDV/jPcp65rb+BX7hcnqpE7Yfa";
        assert!(verify(SIGNED, SIGNATURE, other).is_err(), "autre clé");
        assert!(verify(SIGNED, "pas une signature", TEST_KEY).is_err());
        assert!(verify(SIGNED, "", TEST_KEY).is_err());
    }

    #[test]
    fn the_production_key_is_readable() {
        assert!(minisign_verify::PublicKey::from_base64(PUBLIC_KEY).is_ok());
    }

    fn asset(name: &str, sha: &str) -> VelopackAsset {
        VelopackAsset {
            PackageId: PACKAGE_ID.into(),
            FileName: name.into(),
            SHA256: sha.into(),
            ..VelopackAsset::default()
        }
    }

    #[test]
    fn suspicious_assets_are_dropped() {
        assert!(is_acceptable(&asset(
            "AppLinker.App-1.0.0-full.nupkg",
            "ab"
        )));
        assert!(!is_acceptable(&asset("AppLinker.App-1.0.0-full.nupkg", "")));
        for name in ["", "../x.nupkg", r"..\x.nupkg", "a/b.nupkg", r"C:\x.nupkg"] {
            assert!(!is_acceptable(&asset(name, "ab")), "{name}");
        }
        let mut other = asset("Other-1.0.0-full.nupkg", "ab");
        other.PackageId = "Other".into();
        assert!(!is_acceptable(&other));
    }

    #[test]
    fn only_a_newer_version_is_taken() {
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("1.0.0", "1.0.0-beta.2"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        assert!(!is_newer("n'importe quoi", "1.0.0"));
    }

    #[test]
    fn a_closing_folder_postpones_the_restart() {
        use applinker_ipc::{FolderState, State};
        let folder = |phase| FolderState {
            id: "f".into(),
            phase,
            running: Vec::new(),
        };
        let state = |phase| State {
            folders: vec![folder(Phase::Active), folder(phase)],
            ..State::default()
        };
        assert!(!is_busy(&state(Phase::Idle)));
        assert!(is_busy(&state(Phase::PendingClose)));
        assert!(is_busy(&state(Phase::Closing)));
    }
}
