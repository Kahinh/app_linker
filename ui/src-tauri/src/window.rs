//! Fenêtre principale, créée au lancement et détruite à la fermeture.

use tauri::utils::config::WindowEffectsConfig;
use tauri::webview::PageLoadEvent;
use tauri::window::Effect;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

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

/// Créée masquée, affichée quand la page a fini de charger : pas d'éclair blanc. L'affichage part
/// d'ici et non de la page : WebView2 suspend le rendu (et `requestAnimationFrame`) d'une fenêtre
/// masquée.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("App Linker")
        .inner_size(960.0, 640.0)
        .min_inner_size(640.0, 480.0)
        .center()
        .visible(false)
        .on_page_load(|window, payload| {
            log::info!("page : {:?} ({} ms)", payload.event(), crate::elapsed_ms());
            if payload.event() != PageLoadEvent::Finished {
                return;
            }
            match window.show() {
                Ok(()) => {
                    log::info!("fenêtre affichée ({} ms)", crate::elapsed_ms());
                    crate::placement::maximize_if_needed(&window);
                }
                Err(e) => log::error!("fenêtre non affichée : {e}"),
            }
        });
    if uses_mica() {
        builder = builder.transparent(true).effects(WindowEffectsConfig {
            effects: vec![Effect::Mica],
            ..WindowEffectsConfig::default()
        });
    }
    let window = builder.build()?;
    crate::placement::restore(&window);
    crate::placement::remember(&window);
    Ok(())
}

/// Seconde ouverture (menu du tray, double-clic) : la fenêtre existante revient devant.
pub fn bring_to_front(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let shown = window
        .unminimize()
        .and_then(|()| window.show())
        .and_then(|()| window.set_focus());
    if let Err(e) = shown {
        log::warn!("fenêtre existante non ramenée : {e}");
    }
}
