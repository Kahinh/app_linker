//! Adaptateurs Windows d'App Linker : surveillance et contrôle des processus, tray,
//! démarrage automatique, veille. Tout le code `unsafe` du projet vit ici.
//!
//! Les types et choix purs (états, icônes, menu) sont compilés partout pour être testés ;
//! les appels système sont dans `windows/`, compilé uniquement sous Windows.

pub mod autostart;
pub mod icons;
pub mod shell;

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{
    Error, SingleInstance, notify_running_instance, prefers_french, run, sync_autostart,
    use_per_monitor_dpi,
};
