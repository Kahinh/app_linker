//! `applinker-ui.exe` — interface de configuration d'App Linker, lancée à la demande.
//!
//! Le processus vit le temps de la fenêtre : la fermer quitte l'interface et rend toute sa
//! mémoire (WebView2 compris) ; rien n'est masqué ni gardé en arrière-plan.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod appearance;
mod window;

fn main() {
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![appearance::appearance])
        .setup(|app| Ok(window::create(app.handle())?))
        .run(tauri::generate_context!());
    if let Err(e) = result {
        log::error!("interface : {e}");
    }
}
