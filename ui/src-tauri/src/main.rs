//! `applinker-ui.exe` — interface de configuration d'App Linker, lancée à la demande.
//!
//! Le processus vit le temps de la fenêtre : la fermer quitte l'interface et rend toute sa
//! mémoire (WebView2 compris) ; rien n'est masqué ni gardé en arrière-plan.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod about;
mod appearance;
mod discover;
mod layout;
mod links;
mod picker;
mod placement;
mod resident;
mod store;
mod update;
mod window;

/// Début du processus, pour décomposer le temps d'ouverture dans le journal (#142).
static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Millisecondes écoulées depuis le début du processus.
fn elapsed_ms() -> u128 {
    START.get().map_or(0, |start| start.elapsed().as_millis())
}

fn main() {
    START.get_or_init(std::time::Instant::now);
    // Journal propre à l'interface (`logs\ui\`) : jamais le même fichier que le résident.
    if let Some(dir) = applinker_log::default_dir() {
        applinker_log::init(dir.join("ui"));
        let version = env!("CARGO_PKG_VERSION").to_owned();
        applinker_log::crash::install(dir.join("ui"), "applinker-ui", version);
    }
    // Mode sans fenêtre lancé par le résident à son démarrage : ni WebView ni instance unique.
    if std::env::args().nth(1).as_deref() == Some(update::UPDATE_ARG) {
        log::info!("recherche de mise à jour");
        update::run_once();
        return;
    }
    log::info!("ouverture de l'interface");
    let result = tauri::Builder::default()
        // Une seule interface : une seconde ouverture ramène la fenêtre existante au premier plan.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            window::bring_to_front(app)
        }))
        .manage(store::Store::new())
        .invoke_handler(tauri::generate_handler![
            about::about,
            about::open_logs,
            about::export_diagnostic,
            appearance::appearance,
            store::load_config,
            store::config_changed,
            store::save_config,
            resident::resident_state,
            resident::folder_action,
            resident::resident_activity,
            picker::installed_apps,
            picker::running_apps,
            picker::app_icon,
            picker::pick_file,
            picker::describe_path,
            picker::missing_files,
            links::installed_browsers,
            links::test_links,
            layout::displays,
            layout::capture_layout,
            discover::discover_process,
            update::check_update,
            update::install_update,
            page_error,
            page_ready,
        ])
        .setup(|app| Ok(window::create(app.handle())?))
        .run(tauri::generate_context!());
    if let Err(e) = result {
        log::error!("interface : {e}");
    }
}

/// Erreur JavaScript de la page, consignée dans le journal de l'interface.
#[tauri::command]
fn page_error(message: String) {
    log::error!("page : {message}");
}

/// Premier rendu de la page, données chargées.
#[tauri::command]
fn page_ready() {
    log::info!("contenu affiché ({} ms)", elapsed_ms());
}
