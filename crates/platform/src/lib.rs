//! Adaptateurs Windows d'App Linker : surveillance et contrôle des processus, tray,
//! démarrage automatique, veille. Tout le code `unsafe` du projet vit ici.
//!
//! Les types et choix purs (états, icônes, menu) sont compilés partout pour être testés ;
//! les appels système sont dans `windows/`, compilé uniquement sous Windows.

pub mod appearance;
pub mod autostart;
pub mod cmdline;
pub mod icons;
pub mod shell;
pub mod tree;

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{
    CloseRequest, Error, LaunchError, SingleInstance, launch, notify_running_instance,
    prefers_french, request_close, run, snapshot, supports_mica, sync_autostart, system_accent,
    terminate, use_per_monitor_dpi,
};
