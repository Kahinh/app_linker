//! Lecture et écriture de la configuration d'App Linker.
//!
//! - JSON versionné (`schemaVersion`), migrations successives au chargement.
//! - Écriture atomique : fichier temporaire synchronisé puis renommage, sauvegarde `.bak` préalable.
//! - Configuration illisible : repli sur la sauvegarde, jamais de panique.
//! - Champs inconnus conservés à la réécriture (compatibilité avec une version plus récente).
//! - Aucune écriture hors des appels explicites à [`ConfigStore::save`].

mod merge;
mod migrate;

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use applinker_core::{Config, SCHEMA_VERSION, ValidationError};
use serde_json::Value;

const FILE: &str = "config.json";
const BACKUP: &str = "config.json.bak";
const TEMP: &str = "config.json.tmp";

/// Dossier de configuration par défaut : `%LOCALAPPDATA%\AppLinker\config`.
#[must_use]
pub fn default_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("AppLinker").join("config"))
}

/// Erreur de lecture ou d'écriture de la configuration.
#[derive(Debug)]
pub enum ConfigError {
    Io(io::Error),
    Parse(serde_json::Error),
    Invalid(Vec<ValidationError>),
    /// Configuration écrite par une version plus récente d'App Linker : on ne la touche pas.
    TooNew {
        found: u64,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "accès au fichier de configuration impossible : {e}"),
            Self::Parse(e) => write!(f, "configuration illisible : {e}"),
            Self::Invalid(errors) => {
                f.write_str("configuration incohérente : ")?;
                let list: Vec<String> = errors.iter().map(ToString::to_string).collect();
                f.write_str(&list.join(" ; "))
            }
            Self::TooNew { found } => write!(
                f,
                "configuration créée par une version plus récente (schéma {found}, pris en charge : {SCHEMA_VERSION})"
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<io::Error> for ConfigError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for ConfigError {
    fn from(e: serde_json::Error) -> Self {
        Self::Parse(e)
    }
}

/// D'où vient la configuration chargée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Fichier principal.
    Primary,
    /// Aucun fichier : configuration vide par défaut.
    Default,
    /// Fichier principal inutilisable, sauvegarde utilisée. Le message d'erreur est fourni.
    Backup,
}

/// Configuration chargée et sa provenance.
#[derive(Debug)]
pub struct Loaded {
    pub config: Config,
    pub origin: Origin,
    /// Raison du repli sur la sauvegarde, à journaliser et à signaler.
    pub primary_error: Option<ConfigError>,
}

/// Accès à la configuration sur disque.
#[derive(Debug)]
pub struct ConfigStore {
    dir: PathBuf,
    /// JSON lu au dernier chargement, pour conserver les champs inconnus.
    raw: Option<Value>,
}

impl ConfigStore {
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            raw: None,
        }
    }

    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    /// Charge la configuration, avec repli sur la sauvegarde.
    ///
    /// # Errors
    /// Ni le fichier principal ni la sauvegarde ne sont utilisables, ou la configuration
    /// est plus récente que ce programme ([`ConfigError::TooNew`], jamais masquée par la sauvegarde).
    pub fn load(&mut self) -> Result<Loaded, ConfigError> {
        let primary = self.dir.join(FILE);
        if !primary.exists() && !self.dir.join(BACKUP).exists() {
            self.raw = None;
            return Ok(Loaded {
                config: Config::default(),
                origin: Origin::Default,
                primary_error: None,
            });
        }
        match read(&primary) {
            Ok((config, raw)) => {
                self.raw = Some(raw);
                Ok(Loaded {
                    config,
                    origin: Origin::Primary,
                    primary_error: None,
                })
            }
            Err(e @ ConfigError::TooNew { .. }) => Err(e),
            Err(primary_error) => {
                let Ok((config, raw)) = read(&self.dir.join(BACKUP)) else {
                    return Err(primary_error);
                };
                self.raw = Some(raw);
                Ok(Loaded {
                    config,
                    origin: Origin::Backup,
                    primary_error: Some(primary_error),
                })
            }
        }
    }

    /// Valide puis enregistre la configuration de façon atomique.
    ///
    /// # Errors
    /// Configuration incohérente (rien n'est écrit) ou erreur d'écriture.
    pub fn save(&mut self, config: &Config) -> Result<(), ConfigError> {
        config.validate().map_err(ConfigError::Invalid)?;
        let mut value = serde_json::to_value(config)?;
        if let Some(raw) = &self.raw {
            merge::keep_unknown(&mut value, raw);
        }
        let mut bytes = serde_json::to_vec_pretty(&value)?;
        bytes.push(b'\n');

        fs::create_dir_all(&self.dir)?;
        let primary = self.dir.join(FILE);
        let temp = self.dir.join(TEMP);
        {
            let mut file = fs::File::create(&temp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        if primary.exists() {
            fs::copy(&primary, self.dir.join(BACKUP))?;
        }
        // Remplacement atomique (MoveFileExW avec MOVEFILE_REPLACE_EXISTING sous Windows).
        fs::rename(&temp, &primary)?;
        self.raw = Some(value);
        Ok(())
    }
}

fn read(path: &Path) -> Result<(Config, Value), ConfigError> {
    let text = fs::read_to_string(path)?;
    let raw: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let migrated = migrate::to_current(raw)?;
    let config: Config = serde_json::from_value(migrated.clone())?;
    config.validate().map_err(ConfigError::Invalid)?;
    Ok((config, migrated))
}
