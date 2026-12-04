//! Version d'App Linker, journaux et diagnostic exportable, pour la page Paramètres.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct About {
    version: &'static str,
}

#[tauri::command]
pub fn about() -> About {
    About {
        version: env!("CARGO_PKG_VERSION"),
    }
}

/// Ouvre le dossier des journaux dans l'Explorateur (résident et interface).
#[tauri::command]
pub fn open_logs() -> Result<(), String> {
    let dir = applinker_log::default_dir().ok_or("dossier des journaux inconnu")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // L'Explorateur rend la main aussitôt ; on ne garde aucun processus enfant.
    std::process::Command::new(applinker_platform::explorer())
        .arg(&dir)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// « Exporter le diagnostic » (#64) : zip enregistré là où l'utilisateur le choisit, pour qu'il
/// le joigne lui-même à un signalement. Rien n'est envoyé. `None` si la boîte a été annulée.
#[tauri::command]
pub async fn export_diagnostic(
    window: tauri::WebviewWindow,
    mask: bool,
    title: String,
    filter: String,
) -> Result<Option<String>, String> {
    let owner = crate::picker::owner_of(&window);
    tauri::async_runtime::spawn_blocking(move || export(owner, mask, &title, &filter))
        .await
        .map_err(|e| e.to_string())?
}

fn export(owner: isize, mask: bool, title: &str, filter: &str) -> Result<Option<String>, String> {
    use applinker_log::diagnostic::{Masks, Sources, collect, zip};

    let Some(path) = save_path(owner, title, filter)? else {
        return Ok(None);
    };
    let masks = if mask {
        Masks::from_env(|name| std::env::var(name).ok())
    } else {
        Masks::default()
    };
    let config_dir = applinker_config::default_dir();
    let logs_dir = applinker_log::default_dir();
    let sources = Sources {
        config_dir: config_dir.as_deref(),
        logs_dir: logs_dir.as_deref(),
        // Arguments et requêtes d'URI masqués avec le reste (#141).
        redact_config: mask.then_some(applinker_config::redact as fn(&str) -> Option<String>),
    };
    let archive = zip(&collect(&sources, &system_info(), &masks));
    std::fs::write(&path, archive).map_err(|e| e.to_string())?;
    log::info!("diagnostic exporté (chemins masqués : {mask})");
    Ok(Some(path))
}

#[cfg(windows)]
fn save_path(owner: isize, title: &str, filter: &str) -> Result<Option<String>, String> {
    applinker_platform::pick_save_path(owner, title, filter, "applinker-diagnostic.zip", "zip")
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn save_path(_: isize, _: &str, _: &str) -> Result<Option<String>, String> {
    Err("App Linker ne tourne que sous Windows".into())
}

/// Le poste et l'état du résident, sans rien de personnel.
fn system_info() -> String {
    use applinker_ipc::{Request, Response};

    let resident = match crate::resident::request(&Request::State) {
        Ok(Response::State(state)) if state.config_error => "en cours, configuration illisible",
        Ok(Response::State(state)) if state.paused => "en cours, suspendu",
        Ok(Response::State(_)) => "en cours",
        Ok(_) => "réponse inattendue",
        Err(_) => "injoignable",
    };
    format!(
        "App Linker {}\r\nWindows build {} ({})\r\nRésident : {resident}\r\n",
        env!("CARGO_PKG_VERSION"),
        windows_build(),
        std::env::consts::ARCH,
    )
}

#[cfg(windows)]
fn windows_build() -> u32 {
    applinker_platform::build_number()
}

#[cfg(not(windows))]
fn windows_build() -> u32 {
    0
}
