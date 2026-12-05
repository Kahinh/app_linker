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

/// État du résident ; `None` s'il ne tourne pas (l'interface l'indique). Une erreur s'il
/// tourne sans répondre (pipe indisponible, #141) : l'interface le signale autrement.
#[tauri::command(async)]
pub fn resident_state() -> Result<Option<State>, String> {
    match request(&Request::State) {
        Ok(Response::State(state)) => {
            note(Reach::Ok, "");
            Ok(Some(state))
        }
        Ok(_) => Ok(None),
        Err(e) if is_running() => {
            note(Reach::Silent, &e);
            Err(e)
        }
        Err(e) => {
            note(Reach::Absent, &e);
            Ok(None)
        }
    }
}

/// Joignabilité du résident, journalisée seulement quand elle change : l'interface la relit
/// toutes les 5 s, le journal ne doit pas grossir pour autant.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Reach {
    Ok = 1,
    Absent = 2,
    Silent = 3,
}

static LAST_REACH: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn note(reach: Reach, error: &str) {
    let previous = LAST_REACH.swap(reach as u8, std::sync::atomic::Ordering::Relaxed);
    if previous == reach as u8 {
        return;
    }
    match reach {
        Reach::Ok => {}
        Reach::Absent => log::info!("résident injoignable : {error}"),
        Reach::Silent => log::warn!("résident en marche mais injoignable : {error}"),
    }
}

#[cfg(windows)]
fn is_running() -> bool {
    applinker_platform::is_resident_running()
}

#[cfg(not(windows))]
fn is_running() -> bool {
    false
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
