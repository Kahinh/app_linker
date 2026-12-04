//! Apparence de Windows transmise à la page (accent, matériau).

use serde::Serialize;

#[derive(Serialize)]
pub struct Accent {
    light: String,
    dark: String,
}

#[derive(Serialize)]
pub struct Appearance {
    accent: Option<Accent>,
    mica: bool,
}

/// Relue à chaque retour du focus : l'utilisateur a pu changer d'accent entre-temps.
#[tauri::command]
pub fn appearance() -> Appearance {
    Appearance {
        accent: system_accent(),
        mica: crate::window::uses_mica(),
    }
}

#[cfg(windows)]
fn system_accent() -> Option<Accent> {
    applinker_platform::system_accent().map(|a| Accent {
        light: a.light,
        dark: a.dark,
    })
}

#[cfg(not(windows))]
fn system_accent() -> Option<Accent> {
    None
}
