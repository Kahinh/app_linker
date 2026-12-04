//! Sélecteur d'apps (#68) : apps installées et ouvertes, fichier choisi, icônes. Tout est calculé
//! à la demande hors du fil de l'interface ; la page garde les résultats le temps de la fenêtre.

use applinker_core::LaunchTarget;
use serde::Serialize;

/// Une app proposée, au format de la configuration (`launch`, `detect`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickerApp {
    name: String,
    publisher: String,
    store: bool,
    launch: LaunchTarget,
    detect: Vec<String>,
    /// Désignation shell pour `app_icon`.
    icon: String,
}

#[cfg(windows)]
mod system {
    use applinker_platform::catalog::{Entry, Source};

    use super::PickerApp;

    pub fn convert(entry: Entry) -> PickerApp {
        PickerApp {
            name: entry.name,
            publisher: entry.publisher,
            store: entry.source == Source::Store,
            launch: entry.target,
            detect: entry.detect,
            icon: entry.parsing_name,
        }
    }

    pub fn installed() -> Result<Vec<PickerApp>, String> {
        let apps = applinker_platform::installed_apps().map_err(|e| e.to_string())?;
        Ok(apps.into_iter().map(convert).collect())
    }

    pub fn running() -> Vec<PickerApp> {
        applinker_platform::running_apps()
            .into_iter()
            .map(convert)
            .collect()
    }

    pub fn icon(name: &str, size: u32) -> Option<String> {
        let png = applinker_platform::icon_png(name, size).ok()?;
        Some(format!(
            "data:image/png;base64,{}",
            applinker_platform::png::base64(&png)
        ))
    }

    pub fn describe(path: &str) -> Result<PickerApp, String> {
        applinker_platform::describe_file(path)
            .map(convert)
            .map_err(|e| e.to_string())
    }

    pub fn pick(owner: isize, title: &str, filter: &str) -> Result<Option<PickerApp>, String> {
        let Some(path) =
            applinker_platform::pick_file(owner, title, filter).map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        let entry = applinker_platform::describe_file(&path).map_err(|e| e.to_string())?;
        Ok(Some(convert(entry)))
    }
}

#[cfg(not(windows))]
mod system {
    use super::PickerApp;

    pub fn installed() -> Result<Vec<PickerApp>, String> {
        Ok(Vec::new())
    }

    pub fn running() -> Vec<PickerApp> {
        Vec::new()
    }

    pub fn icon(_: &str, _: u32) -> Option<String> {
        None
    }

    pub fn describe(_: &str) -> Result<PickerApp, String> {
        Err("App Linker ne tourne que sous Windows".into())
    }

    pub fn pick(_: isize, _: &str, _: &str) -> Result<Option<PickerApp>, String> {
        Ok(None)
    }
}

/// Exécute un appel système bloquant (COM, disque) sur un fil dédié.
pub(crate) async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())
}

/// Liste « Toutes les applications » du menu Démarrer.
#[tauri::command]
pub async fn installed_apps() -> Result<Vec<PickerApp>, String> {
    let start = std::time::Instant::now();
    let apps = blocking(system::installed).await??;
    log::info!("{} apps installées en {:?}", apps.len(), start.elapsed());
    Ok(apps)
}

/// Apps qui ont une fenêtre ouverte.
#[tauri::command]
pub async fn running_apps() -> Result<Vec<PickerApp>, String> {
    blocking(system::running).await
}

/// Icône en URL `data:` ; `None` si Windows n'en fournit pas.
#[tauri::command]
pub async fn app_icon(icon: String, size: u32) -> Result<Option<String>, String> {
    if is_network_path(&icon) {
        return Ok(None);
    }
    blocking(move || system::icon(&icon, size.clamp(16, 256))).await
}

/// « Parcourir un fichier… » : boîte de dialogue Windows, modale pour la fenêtre de l'interface.
#[tauri::command]
pub async fn pick_file(
    window: tauri::WebviewWindow,
    title: String,
    filter: String,
) -> Result<Option<PickerApp>, String> {
    let owner = owner_of(&window);
    blocking(move || system::pick(owner, &title, &filter)).await?
}

/// Exécutable ou raccourci déposé sur la fenêtre.
#[tauri::command]
pub async fn describe_path(path: String) -> Result<PickerApp, String> {
    blocking(move || system::describe(&path)).await?
}

/// Exécutables introuvables (app désinstallée ou déplacée), pour le signaler dans le dossier.
#[tauri::command]
pub async fn missing_files(paths: Vec<String>) -> Result<Vec<String>, String> {
    blocking(move || {
        paths
            .into_iter()
            .filter(|p| !is_network_path(p) && !std::path::Path::new(p).is_file())
            .collect()
    })
    .await
}

/// Chemin réseau (`\\serveur\…`) : le sonder sans action de l'utilisateur ouvrirait une
/// connexion SMB et enverrait son empreinte NTLM au serveur (#141).
fn is_network_path(path: &str) -> bool {
    let p = path.trim_start();
    p.starts_with(r"\\") || p.starts_with("//")
}

#[cfg(windows)]
pub fn owner_of(window: &tauri::WebviewWindow) -> isize {
    window.hwnd().map_or(0, |hwnd| hwnd.0 as isize)
}

#[cfg(not(windows))]
pub fn owner_of(_: &tauri::WebviewWindow) -> isize {
    0
}

#[cfg(test)]
mod tests {
    use super::is_network_path;

    #[test]
    fn network_paths_are_recognized() {
        assert!(is_network_path(r"\\srv\partage\a.exe"));
        assert!(is_network_path("//srv/partage/a.exe"));
        assert!(!is_network_path(r"C:\Apps\a.exe"));
    }
}
