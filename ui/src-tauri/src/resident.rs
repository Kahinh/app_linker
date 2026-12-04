//! Dialogue avec le résident `applinker.exe` par l'IPC (pipe nommé de l'utilisateur).

use applinker_ipc::{Activity, Request, Response, State};

/// Envoie une demande et attend la réponse (quelques millisecondes : le résident répond
/// depuis sa boucle de messages).
pub fn request(request: &Request) -> Result<Response, String> {
    let mut pipe = connect()?;
    applinker_ipc::exchange(&mut pipe, request).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn connect() -> Result<std::fs::File, String> {
    applinker_platform::connect_resident().map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn connect() -> Result<std::fs::File, String> {
    Err("App Linker ne tourne que sous Windows".into())
}

/// État du résident ; `None` s'il ne tourne pas (l'interface l'indique).
#[tauri::command(async)]
pub fn resident_state() -> Option<State> {
    match request(&Request::State) {
        Ok(Response::State(state)) => Some(state),
        Ok(_) => None,
        Err(e) => {
            log::info!("résident injoignable : {e}");
            None
        }
    }
}

/// « Ouvrir le dossier » / « Fermer le dossier », comme depuis le menu de la zone de notification.
#[tauri::command(async)]
pub fn folder_action(folder: String, open: bool) -> Result<(), String> {
    let request = if open {
        Request::OpenFolder { folder }
    } else {
        Request::CloseFolder { folder }
    };
    match self::request(&request)? {
        Response::Error { message } => Err(message),
        _ => Ok(()),
    }
}

/// Dernières actions du résident ; vide s'il ne tourne pas ou ne connaît pas la demande.
#[tauri::command(async)]
pub fn resident_activity() -> Vec<Activity> {
    match request(&Request::Activity) {
        Ok(Response::Activity { entries }) => entries,
        _ => Vec::new(),
    }
}
