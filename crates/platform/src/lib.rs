//! Adaptateurs Windows d'App Linker : surveillance et contrôle des processus, tray,
//! démarrage automatique, veille. Tout le code `unsafe` du projet vit ici.
//!
//! Les types et choix purs (états, icônes, menu) sont compilés partout pour être testés ;
//! les appels système sont dans `windows/`, compilé uniquement sous Windows.

pub mod appearance;
pub mod autostart;
pub mod catalog;
pub mod cmdline;
pub mod icons;
pub mod png;
pub mod shell;
pub mod tree;

#[cfg(windows)]
mod windows;

/// Explorateur de Windows par son chemin complet : jamais cherché dans le dossier de
/// l'application (audit #128).
#[must_use]
pub fn explorer() -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    std::path::Path::new(&root).join("explorer.exe")
}

#[cfg(windows)]
pub use windows::{
    CloseRequest, Error, LaunchError, SingleInstance, build_number, confirm, connect_resident,
    describe_file, icon_png, installed_apps, is_resident_running, launch, notify_running_instance,
    pick_file, pick_save_path, pipe_name, prefers_french, remove_autostart, request_close, run,
    running_apps, snapshot, supports_mica, sync_autostart, system_accent, terminate,
    trim_working_set, use_efficiency_mode, use_per_monitor_dpi,
};
