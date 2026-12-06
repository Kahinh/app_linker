//! `applinker.exe` — processus résident d'App Linker.
#![cfg_attr(windows, windows_subsystem = "windows")]
// Hors Windows, seuls les tests utilisent ces modules.
#![cfg_attr(not(windows), allow(dead_code))]

mod activity;
mod flyout;
mod host;
mod launched;
mod lifecycle;
mod menu;
mod resident;
mod strings;

#[cfg(all(test, windows))]
mod e2e_tests;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            log::error!("arrêt sur erreur : {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Le résident ne tourne que sous Windows ; ailleurs, seuls les tests sont utiles.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn run() -> Result<(), applinker_platform::Error> {
    use applinker_platform as platform;

    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(hook) = lifecycle::Hook::parse(&args) {
        lifecycle::handle(hook);
        return Ok(());
    }
    // `--background` : lancement automatique à l'ouverture de session, sans rien afficher.
    let background = args.iter().any(|a| a == "--background");
    // Premier lancement juste après l'installation : l'interface accueille l'utilisateur.
    // `--open` : relance après une mise à jour demandée depuis l'interface, qui se rouvre.
    let open_ui =
        std::env::var_os("VELOPACK_FIRSTRUN").is_some() || args.iter().any(|a| a == "--open");
    let Some(_instance) = platform::SingleInstance::acquire()? else {
        if !background {
            platform::notify_running_instance()?;
        }
        return Ok(());
    };
    let logs = applinker_log::default_dir();
    if let Some(dir) = &logs {
        applinker_log::init(dir.clone());
        applinker_log::crash::install(dir.clone(), "applinker", version());
    }
    log::info!("démarrage, version {}", version());
    let crashed = logs.as_deref().and_then(applinker_log::crash::take_unseen);
    if let Some(report) = &crashed {
        log::warn!("le lancement précédent a planté : {}", report.display());
    }
    platform::use_per_monitor_dpi();
    platform::use_efficiency_mode();

    let config_dir = applinker_config::default_dir();
    let (config, unreadable) = load_config(config_dir.as_deref());
    if !unreadable {
        sync_autostart(config.settings.start_with_windows);
    }
    let strings = strings::select(&config.settings.language, platform::prefers_french());
    let mut host = host::DesktopHost { config_dir };
    if open_ui {
        resident::Host::open(&mut host);
    }
    let launched = host.load_launched();
    let mut resident = resident::Resident::new(strings, expand(config), unreadable, host);
    resident.remember(&launched);
    if crashed.is_some() {
        resident.announce_crash();
    }
    let result = platform::run(&mut resident);
    log::info!("arrêt");
    result
}

/// Configuration à utiliser, et si elle est illisible (le résident tourne alors à vide,
/// sans toucher au fichier, et l'icône le signale).
#[cfg(windows)]
fn load_config(dir: Option<&std::path::Path>) -> (applinker_core::Config, bool) {
    let Some(dir) = dir else {
        return (applinker_core::Config::default(), false);
    };
    match applinker_config::ConfigStore::new(dir).load() {
        Ok(loaded) => {
            if let Some(warning) = loaded.warning() {
                log::warn!("{warning}");
            }
            (loaded.config, false)
        }
        Err(e) => {
            log::error!("{e}");
            (applinker_core::Config::default(), true)
        }
    }
}

/// Réécrit l'entrée de démarrage si le réglage ou le chemin de l'exécutable a changé
/// (après une mise à jour notamment). Les builds de développement n'y touchent pas.
#[cfg(windows)]
fn sync_autostart(enabled: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    let exe = match std::env::current_exe() {
        Ok(exe) => exe.to_string_lossy().into_owned(),
        Err(e) => {
            log::error!("chemin de l'exécutable : {e}");
            return;
        }
    };
    match applinker_platform::sync_autostart(enabled, &exe) {
        Ok(state) => log::info!("démarrage avec Windows : {state:?}"),
        Err(e) => log::error!("démarrage avec Windows : {e}"),
    }
}

/// Développe les variables d'environnement (`%LOCALAPPDATA%`…) des chemins de la configuration.
fn expand(config: applinker_core::Config) -> applinker_core::Config {
    config.expanded(&|name| std::env::var(name).ok())
}

/// Version et commit (`APPLINKER_COMMIT`, fourni par la CI de préversion), ex. `0.1.0 (3f2a9c1)`.
fn version() -> String {
    let base = env!("CARGO_PKG_VERSION");
    match option_env!("APPLINKER_COMMIT") {
        Some(commit) => format!("{base} ({})", &commit[..commit.len().min(7)]),
        None => base.to_owned(),
    }
}
