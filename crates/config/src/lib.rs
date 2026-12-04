//! Lecture et écriture de la configuration d'App Linker.
//!
//! - JSON versionné (`schemaVersion`), migrations successives au chargement.
//! - Écriture atomique : fichier temporaire synchronisé puis renommage, sauvegarde `.bak` préalable.
//! - Changement de schéma (mise à jour ou retour à une version antérieure) : le fichier d'origine
//!   est conservé tel quel dans `config.json.v{N}.bak` avant d'être remplacé ; une version plus
//!   ancienne retrouve ainsi la configuration qu'elle avait laissée.
//! - Configuration illisible : repli sur la sauvegarde, jamais de panique.
//! - Champs inconnus conservés à la réécriture (compatibilité avec une version plus récente).
//! - Aucune écriture hors des appels explicites à [`ConfigStore::save`].

mod merge;
mod redact;

pub use redact::redact;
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
    /// Fichier plus grand que [`MAX_CONFIG_BYTES`].
    TooLarge,
    /// Fichier modifié ailleurs (menu de l'icône, autre fenêtre) depuis sa lecture : rien
    /// n'est écrit, pour ne pas écraser ce changement (#142).
    Changed,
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
            Self::TooLarge => write!(
                f,
                "fichier de configuration trop volumineux (plus de {} Ko)",
                MAX_CONFIG_BYTES / 1024
            ),
            Self::Changed => f.write_str("configuration modifiée ailleurs depuis sa lecture"),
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
    /// Fichier principal écrit par une version plus récente (retour arrière) : la configuration
    /// laissée par cette version avant la mise à jour est utilisée.
    Snapshot,
}

/// Configuration chargée et sa provenance.
#[derive(Debug)]
pub struct Loaded {
    pub config: Config,
    pub origin: Origin,
    /// Raison du repli sur la sauvegarde, à journaliser et à signaler.
    pub primary_error: Option<ConfigError>,
}

impl Loaded {
    /// Ce qu'il faut journaliser quand la configuration ne vient pas du fichier principal.
    #[must_use]
    pub fn warning(&self) -> Option<String> {
        let error = self.primary_error.as_ref()?;
        Some(match self.origin {
            Origin::Snapshot => {
                format!(
                    "{error} : configuration laissée par cette version avant la mise à jour utilisée"
                )
            }
            _ => format!("configuration principale illisible, sauvegarde utilisée : {error}"),
        })
    }
}

/// Accès à la configuration sur disque.
#[derive(Debug)]
pub struct ConfigStore {
    dir: PathBuf,
    /// JSON lu au dernier chargement, pour conserver les champs inconnus.
    raw: Option<Value>,
    /// Schéma du fichier principal sur disque quand il diffère du schéma courant : il sera
    /// conservé à part avant d'être remplacé.
    foreign_schema: Option<u64>,
    /// Empreinte du fichier principal au dernier chargement ou enregistrement.
    seen: Option<u64>,
}

impl ConfigStore {
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            raw: None,
            foreign_schema: None,
            seen: None,
        }
    }

    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    /// Charge la configuration, avec repli sur la sauvegarde. Ne modifie aucun fichier.
    ///
    /// # Errors
    /// Ni le fichier principal ni la sauvegarde ne sont utilisables, ou la configuration
    /// est plus récente que ce programme ([`ConfigError::TooNew`], jamais masquée par la
    /// sauvegarde) sans instantané laissé par cette version.
    pub fn load(&mut self) -> Result<Loaded, ConfigError> {
        let primary = self.dir.join(FILE);
        self.raw = None;
        self.foreign_schema = None;
        self.seen = Some(fingerprint(&primary));
        if !primary.exists() && !self.dir.join(BACKUP).exists() {
            return Ok(Loaded {
                config: Config::default(),
                origin: Origin::Default,
                primary_error: None,
            });
        }
        match read(&primary) {
            Ok(read) => {
                self.foreign_schema =
                    (read.schema != u64::from(SCHEMA_VERSION)).then_some(read.schema);
                self.raw = Some(read.raw);
                Ok(Loaded {
                    config: read.config,
                    origin: Origin::Primary,
                    primary_error: None,
                })
            }
            Err(ConfigError::TooNew { found }) => {
                let snapshot = snapshot_path(&self.dir, u64::from(SCHEMA_VERSION));
                let Ok(read) = read(&snapshot) else {
                    return Err(ConfigError::TooNew { found });
                };
                self.foreign_schema = Some(found);
                self.raw = Some(read.raw);
                Ok(Loaded {
                    config: read.config,
                    origin: Origin::Snapshot,
                    primary_error: Some(ConfigError::TooNew { found }),
                })
            }
            Err(primary_error) => {
                let Ok(read) = read(&self.dir.join(BACKUP)) else {
                    return Err(primary_error);
                };
                self.raw = Some(read.raw);
                Ok(Loaded {
                    config: read.config,
                    origin: Origin::Backup,
                    primary_error: Some(primary_error),
                })
            }
        }
    }

    /// Le fichier principal a changé depuis le dernier chargement ou enregistrement.
    #[must_use]
    pub fn changed_elsewhere(&self) -> bool {
        self.seen
            .is_some_and(|seen| seen != fingerprint(&self.dir.join(FILE)))
    }

    /// Valide puis enregistre la configuration de façon atomique.
    ///
    /// # Errors
    /// Configuration incohérente ou fichier modifié ailleurs depuis le dernier
    /// [`Self::load`] (rien n'est écrit), ou erreur d'écriture.
    pub fn save(&mut self, config: &Config) -> Result<(), ConfigError> {
        config.validate().map_err(ConfigError::Invalid)?;
        if self.changed_elsewhere() {
            return Err(ConfigError::Changed);
        }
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
            if let Some(schema) = self.foreign_schema {
                fs::copy(&primary, snapshot_path(&self.dir, schema))?;
            }
            // Un principal illisible ne remplace jamais la sauvegarde : c'est peut-être la
            // seule bonne copie (audit #128).
            if read(&primary).is_ok() {
                fs::copy(&primary, self.dir.join(BACKUP))?;
            }
        }
        // Remplacement atomique (MoveFileExW avec MOVEFILE_REPLACE_EXISTING sous Windows).
        fs::rename(&temp, &primary)?;
        self.seen = Some(hash(&bytes));
        self.raw = Some(value);
        self.foreign_schema = None;
        Ok(())
    }
}

/// Empreinte du contenu d'un fichier ; celle du vide pour un fichier absent ou illisible.
fn fingerprint(path: &Path) -> u64 {
    hash(&fs::read(path).unwrap_or_default())
}

fn hash(bytes: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// Fichier où est conservée la dernière configuration au schéma `schema`.
fn snapshot_path(dir: &Path, schema: u64) -> PathBuf {
    dir.join(format!("{FILE}.v{schema}.bak"))
}

struct Read {
    config: Config,
    /// Document migré au schéma courant.
    raw: Value,
    /// Schéma du fichier lu, avant migration.
    schema: u64,
}

/// Au-delà, le fichier n'est pas une configuration d'App Linker : refusé sans être chargé
/// en mémoire (R-C2). Une configuration réelle pèse quelques Ko.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

fn read(path: &Path) -> Result<Read, ConfigError> {
    if fs::metadata(path)?.len() > MAX_CONFIG_BYTES {
        return Err(ConfigError::TooLarge);
    }
    let text = fs::read_to_string(path)?;
    let doc: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    let schema = migrate::version_of(&doc);
    let raw = migrate::to_current(doc)?;
    let config: Config = serde_json::from_value(raw.clone())?;
    config.validate().map_err(ConfigError::Invalid)?;
    Ok(Read {
        config,
        raw,
        schema,
    })
}
