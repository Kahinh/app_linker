//! Fenêtre réservée aux liens d'un dossier (#47) : reconnue à son apparition (shell hook déjà en
//! place), fermée avec le dossier (#182). Vide au repos : rien n'est attendu ni retenu tant
//! qu'aucun dossier n'a ouvert ses liens dans une nouvelle fenêtre.

use std::collections::HashMap;

use applinker_core::FolderId;
use applinker_core::engine::ProcessInfo;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetTickCount64;

use super::process::{close_window, window_owner};
use super::window::is_app_window;
use crate::placement::file_name;

/// Nouvelle fenêtre attendue d'un navigateur.
struct Expected {
    folder: FolderId,
    /// Nom d'image en minuscules (`chrome.exe`).
    browser: String,
    until: u64,
}

/// Fenêtre de liens ouverte, avec le processus qui la possédait à son apparition.
struct Opened {
    window: HWND,
    owner: ProcessInfo,
}

#[derive(Default)]
pub struct LinkWindows {
    expected: Vec<Expected>,
    opened: HashMap<FolderId, Vec<Opened>>,
}

impl LinkWindows {
    /// Le dossier vient d'ouvrir ses liens : la prochaine fenêtre de chacun de ces navigateurs,
    /// dans les `wait_ms`, est la sienne. Remplace ce qui restait d'une activation précédente.
    pub fn expect(&mut self, folder: &FolderId, browsers: &[String], wait_ms: u32) {
        self.forget(folder);
        let until = now() + u64::from(wait_ms);
        self.expected
            .extend(browsers.iter().map(|browser| Expected {
                folder: folder.clone(),
                browser: browser.clone(),
                until,
            }));
    }

    /// Nouvelle fenêtre de premier niveau (shell hook) : est-ce une fenêtre de liens attendue ?
    pub fn on_window_created(&mut self, window: HWND) {
        if self.expected.is_empty() {
            return;
        }
        let now = now();
        self.expected.retain(|e| e.until > now);
        if self.expected.is_empty() || !is_app_window(window) {
            return;
        }
        let Some(owner) = window_owner(window) else {
            return;
        };
        let browser = file_name(&owner.image);
        let Some(index) = self.expected.iter().position(|e| e.browser == browser) else {
            return;
        };
        let expected = self.expected.swap_remove(index);
        self.opened
            .entry(expected.folder)
            .or_default()
            .push(Opened { window, owner });
    }

    /// Ferme les fenêtres de liens du dossier encore ouvertes ; celles que l'utilisateur a déjà
    /// fermées sont ignorées. Renvoie le nombre de fenêtres auxquelles la demande est partie.
    pub fn close(&mut self, folder: &FolderId) -> usize {
        self.expected.retain(|e| &e.folder != folder);
        self.opened
            .remove(folder)
            .unwrap_or_default()
            .iter()
            .filter(|o| close_window(o.window, &o.owner))
            .count()
    }

    fn forget(&mut self, folder: &FolderId) {
        self.expected.retain(|e| &e.folder != folder);
        self.opened.remove(folder);
    }
}

fn now() -> u64 {
    // SAFETY: fonction sans paramètre.
    unsafe { GetTickCount64() }
}
