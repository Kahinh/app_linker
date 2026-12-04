//! Fenêtre principale, créée au lancement et détruite à la fermeture.

use tauri::utils::config::WindowEffectsConfig;
use tauri::window::Effect;
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder};

/// Mica sous Windows 11 ; fond uni (peint par la page) ailleurs.
pub fn uses_mica() -> bool {
    #[cfg(windows)]
    {
        applinker_platform::supports_mica()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Créée masquée : la page l'affiche une fois rendue, sans éclair blanc.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("App Linker")
        .inner_size(960.0, 640.0)
        .min_inner_size(640.0, 480.0)
        .center()
        .visible(false);
    if uses_mica() {
        builder = builder.transparent(true).effects(WindowEffectsConfig {
            effects: vec![Effect::Mica],
            ..WindowEffectsConfig::default()
        });
    }
    builder.build().map(drop)
}
