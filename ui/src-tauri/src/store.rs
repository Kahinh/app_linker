//! Configuration lue et enregistrée par l'interface ; le résident est prévenu après chaque
//! enregistrement et applique la nouvelle configuration sans rien lancer.

use std::sync::Mutex;

use applinker_config::{ConfigError, ConfigStore};
use applinker_core::Config;
use serde::Serialize;
use tauri::State;

/// Magasin partagé par les commandes : il garde le JSON lu pour conserver les champs inconnus.
pub struct Store(Mutex<Option<ConfigStore>>);

impl Store {
    pub fn new() -> Self {
        Self(Mutex::new(
            applinker_config::default_dir().map(ConfigStore::new),
        ))
    }
}

#[derive(Serialize)]
pub struct Loaded {
    config: Config,
    /// Fichier principal illisible : la sauvegarde a été chargée.
    recovered: bool,
}

#[tauri::command(async)]
pub fn load_config(store: State<'_, Store>) -> Result<Loaded, String> {
    let loaded = with_store(&store, ConfigStore::load).map_err(|e| e.to_string())?;
    log::info!("configuration lue ({} ms)", crate::elapsed_ms());
    Ok(Loaded {
        config: loaded.config,
        recovered: loaded.primary_error.is_some(),
    })
}

/// Le fichier a changé depuis sa lecture (menu de l'icône) : l'interface le relit au retour du focus.
#[tauri::command(async)]
pub fn config_changed(store: State<'_, Store>) -> bool {
    with_store(&store, |s| Ok(s.changed_elsewhere())).unwrap_or(false)
}

/// Erreur d'enregistrement : les incohérences sont listées une par une.
#[derive(Serialize)]
pub struct SaveError {
    message: String,
    problems: Vec<String>,
    /// Fichier modifié ailleurs depuis sa lecture : l'interface le relit (#142).
    changed: bool,
}

#[tauri::command(async)]
pub fn save_config(store: State<'_, Store>, config: Config) -> Result<(), SaveError> {
    with_store(&store, |s| s.save(&config)).map_err(|e| match e {
        ConfigError::Invalid(problems) => SaveError {
            message: String::new(),
            problems: problems.iter().map(ToString::to_string).collect(),
            changed: false,
        },
        other => SaveError {
            message: other.to_string(),
            problems: Vec::new(),
            changed: matches!(other, ConfigError::Changed),
        },
    })?;
    // Résident absent ou occupé : il lira le fichier à son prochain démarrage.
    if let Err(e) = crate::resident::request(&applinker_ipc::Request::Reload) {
        log::warn!("résident non prévenu : {e}");
    }
    Ok(())
}

fn with_store<T>(
    store: &Store,
    f: impl FnOnce(&mut ConfigStore) -> Result<T, ConfigError>,
) -> Result<T, ConfigError> {
    let mut guard = store
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let store = guard.as_mut().ok_or_else(|| {
        ConfigError::Io(std::io::Error::other(
            "dossier de configuration introuvable",
        ))
    })?;
    f(store)
}
