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

/// Exécuté par WebView2 avant les scripts de la page (non soumis à la CSP).
const MICA_FIRST: &str = "(() => { const set = () => document.documentElement && \
    (document.documentElement.dataset.material = 'mica'); \
    if (!set()) document.addEventListener('readystatechange', set, { once: true }); })();";

/// Avec Mica (Windows 11), affichée dès sa création : le matériau remplit la fenêtre le temps que
/// WebView2 démarre (l'essentiel de l'ouverture, #142). Sans Mica, créée masquée et affichée quand
/// la page a fini de charger : pas d'éclair blanc. L'affichage part d'ici et non de la page :
/// WebView2 suspend le rendu (et `requestAnimationFrame`) d'une fenêtre masquée.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("App Linker")
        .inner_size(960.0, 640.0)
        .min_inner_size(640.0, 480.0)
        .center()
        .visible(false)
        .on_page_load(|window, payload| {
            log::info!("page : {:?} ({} ms)", payload.event(), crate::elapsed_ms());
            if payload.event() == PageLoadEvent::Finished && !window.is_visible().unwrap_or(true) {
                show(&window);
            }
        });
    if uses_mica() {
        // Matériau posé avant le premier rendu : sans lui, le fond uni de la page passerait
        // entre le Mica de l'ouverture et celui que la page applique après avoir lu l'apparence.
        builder = builder.initialization_script(MICA_FIRST);
        builder = builder.transparent(true).effects(WindowEffectsConfig {
            effects: vec![Effect::Mica],
            ..WindowEffectsConfig::default()
        });
    }
    let window = builder.build()?;
    crate::placement::restore(&window);
    crate::placement::remember(&window);
    if uses_mica() {
        show(&window);
    }
    Ok(())
}

fn show(window: &tauri::WebviewWindow) {
    match window.show() {
        Ok(()) => {
            log::info!("fenêtre affichée ({} ms)", crate::elapsed_ms());
            crate::placement::maximize_if_needed(window);
        }
        Err(e) => log::error!("fenêtre non affichée : {e}"),
    }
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
