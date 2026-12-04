//! `applinker-ui.exe` — interface de configuration d'App Linker, lancée à la demande.
//!
//! Le processus vit le temps de la fenêtre : la fermer quitte l'interface et rend toute sa
//! mémoire (WebView2 compris) ; rien n'est masqué ni gardé en arrière-plan.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod appearance;
mod resident;
mod store;
mod window;

fn main() {
    let result = tauri::Builder::default()
        // Une seule interface : une seconde ouverture ramène la fenêtre existante au premier plan.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            window::bring_to_front(app)
        }))
        .manage(store::Store::new())
        .invoke_handler(tauri::generate_handler![
            appearance::appearance,
            store::load_config,
            store::save_config,
            resident::resident_state,
            resident::folder_action,
        ])
        .setup(|app| Ok(window::create(app.handle())?))
        .run(tauri::generate_context!());
    if let Err(e) = result {
        log::error!("interface : {e}");
    }
}
