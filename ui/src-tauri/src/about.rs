//! Version d'App Linker et accès aux journaux, pour la page Paramètres.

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
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}
