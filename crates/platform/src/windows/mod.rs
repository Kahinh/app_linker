//! Appels système Windows. Chaque bloc `unsafe` justifie ses invariants.

mod appearance;
mod autostart;
mod catalog;
mod event_loop;
mod instance;
mod launch;
mod monitor;
mod pipe;
mod process;
mod system;
mod tray;
mod user;
mod waits;

pub use appearance::{supports_mica, system_accent};
pub use autostart::{remove_autostart, sync_autostart};
pub use catalog::{
    describe_file, icon_png, installed_apps, pick_file, pick_save_path, running_apps,
};
pub use event_loop::run;
pub use instance::{SingleInstance, notify_running_instance};
pub use launch::{LaunchError, launch};
pub use pipe::{connect_resident, pipe_name};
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
