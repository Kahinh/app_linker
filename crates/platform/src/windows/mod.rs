//! Appels système Windows. Chaque bloc `unsafe` justifie ses invariants.

mod appearance;
mod autostart;
mod browsers;
mod catalog;
mod discover;
mod environment;
mod event_loop;
mod flyout;
mod instance;
mod launch;
mod link_windows;
mod monitor;
mod pipe;
mod placement;
mod process;
mod system;
mod tray;
mod user;
mod waits;
mod window;

pub use appearance::{supports_mica, system_accent};
pub use autostart::{remove_autostart, sync_autostart};
pub use browsers::{default_browser_exe, installed_browsers, open_links};
pub use catalog::{
    describe_file, icon_png, installed_apps, pick_file, pick_save_path, running_apps,
};
pub use discover::discover_process;
pub use event_loop::run;
pub use instance::{SingleInstance, is_resident_running, notify_running_instance};
pub use launch::{LaunchError, launch, spawn};
pub use pipe::{connect_resident, pipe_name};
pub use placement::{displays, window_layout};
pub use process::{CloseRequest, request_close, snapshot, terminate};
pub use system::{
    build_number, confirm, prefers_french, trim_working_set, use_efficiency_mode,
    use_per_monitor_dpi,
};

/// Erreur d'un appel système.
pub type Error = windows::core::Error;

/// Classe de la fenêtre cachée du résident ; sert aussi à la retrouver depuis une seconde instance.
const WINDOW_CLASS: windows::core::PCWSTR = windows::core::w!("AppLinker.Resident");

/// Demande d'ouverture envoyée par une seconde instance.
const MSG_OPEN: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 2;

/// COM initialisé en STA pour le thread courant, le temps de vie de la garde : requis par les
/// API du shell (`ShellExecuteExW`, catalogue d'apps).
struct Com(bool);

impl Com {
    fn init() -> Self {
        use windows::Win32::System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
        };
        // SAFETY: appel sans pointeur ; un thread déjà initialisé autrement répond RPC_E_CHANGED_MODE
        // et reste utilisable tel quel (pas de désinitialisation dans ce cas).
        Self(
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
                .is_ok(),
        )
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: équilibre l'initialisation réussie de ce thread.
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}
