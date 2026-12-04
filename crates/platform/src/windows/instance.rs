//! Instance unique par session : mutex nommé, signalement de l'instance existante.

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};
use windows::core::{PCWSTR, w};

use super::{Error, MSG_OPEN, WINDOW_CLASS};

/// `Local\` : une instance par session utilisateur (sessions RDP et changement rapide d'utilisateur compris).
const MUTEX_NAME: PCWSTR = w!("Local\\AppLinker.7f3c2a9e-5b1d-4e8a-9c6f-2d4b8e1a0c57");

/// Mutex détenu pendant toute la vie du résident.
#[derive(Debug)]
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    /// Prend le verrou d'instance ; `None` si une autre instance tourne déjà.
    ///
    /// # Errors
    /// Création du mutex impossible.
    pub fn acquire() -> Result<Option<Self>, Error> {
        // SAFETY: nom constant terminé par NUL, attributs de sécurité par défaut.
        let handle = unsafe { CreateMutexW(None, false, MUTEX_NAME) }?;
        // SAFETY: lu immédiatement après CreateMutexW, sur le même thread.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: handle valide renvoyé ci-dessus, fermé une seule fois.
            unsafe { CloseHandle(handle) }?;
            return Ok(None);
        }
        Ok(Some(Self(handle)))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: handle possédé par cette valeur, fermé une seule fois.
        if let Err(e) = unsafe { CloseHandle(self.0) } {
            log::warn!("fermeture du verrou d'instance : {e}");
        }
    }
}

/// Demande à l'instance en cours d'ouvrir son interface.
///
/// # Errors
/// Fenêtre de l'instance introuvable (en cours de démarrage ou d'arrêt).
pub fn notify_running_instance() -> Result<(), Error> {
    // SAFETY: nom de classe constant ; aucun titre recherché.
    let hwnd = unsafe { FindWindowW(WINDOW_CLASS, PCWSTR::null()) }?;
    // SAFETY: message sans pointeur ; une fenêtre disparue fait seulement échouer l'envoi.
    unsafe { PostMessageW(Some(hwnd), MSG_OPEN, Default::default(), Default::default()) }
}

/// Le résident de cette session tourne (sa fenêtre existe), qu'il réponde ou non au pipe.
#[must_use]
pub fn is_resident_running() -> bool {
    // SAFETY: nom de classe constant ; aucun titre recherché.
    unsafe { FindWindowW(WINDOW_CLASS, PCWSTR::null()) }.is_ok()
}
