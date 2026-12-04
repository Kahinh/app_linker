//! Journal local borné et rotatif d'App Linker.
//!
//! - `%LOCALAPPDATA%\AppLinker\logs\applinker.log`, rotation par taille : 3 fichiers de 1 Mo au plus.
//! - Une ligne = un `write` non tamponné : rien n'est perdu en cas d'arrêt brutal, et rien
//!   n'est écrit au repos puisque rien n'est journalisé au repos.
//! - Fichier ouvert à la première ligne seulement ; niveau `info` par défaut,
//!   `APPLINKER_LOG=debug` (ou `trace`, `warn`, `error`) pour le modifier.

pub mod crash;
pub mod diagnostic;
mod time;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use log::{LevelFilter, Log, Metadata, Record};

/// Taille maximale d'un fichier avant rotation.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Nombre de fichiers conservés (le courant compris).
pub const FILES: usize = 3;

const NAME: &str = "applinker";

/// Dossier des journaux par défaut : `%LOCALAPPDATA%\AppLinker\logs`.
#[must_use]
pub fn default_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("AppLinker").join("logs"))
}

/// Installe le journal global. Sans effet si un journal est déjà installé.
pub fn init(dir: PathBuf) {
    static LOGGER: OnceLock<FileLog> = OnceLock::new();
    let level = level_from(std::env::var("APPLINKER_LOG").ok().as_deref());
    let logger = LOGGER.get_or_init(|| FileLog::new(dir, MAX_FILE_BYTES));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(level);
    }
}

fn level_from(value: Option<&str>) -> LevelFilter {
    value
        .and_then(|v| v.parse().ok())
        .unwrap_or(LevelFilter::Info)
}

/// Journal dans des fichiers rotatifs.
#[derive(Debug)]
pub struct FileLog {
    dir: PathBuf,
    max_bytes: u64,
    current: Mutex<Option<Current>>,
}

#[derive(Debug)]
struct Current {
    file: File,
    len: u64,
}

impl FileLog {
    #[must_use]
    pub fn new(dir: PathBuf, max_bytes: u64) -> Self {
        Self {
            dir,
            max_bytes,
            current: Mutex::new(None),
        }
    }

    /// Ajoute une ligne, en tournant les fichiers si nécessaire.
    ///
    /// # Errors
    /// Écriture impossible (disque plein, droits).
    pub fn append(&self, line: &str) -> io::Result<()> {
        let mut guard = self
            .current
            .lock()
            .map_err(|_| io::Error::other("journal empoisonné"))?;
        let len = u64::try_from(line.len()).unwrap_or(u64::MAX);
        if guard.is_none() {
            *guard = Some(open(&self.dir)?);
        }
        if guard
            .as_ref()
            .is_some_and(|c| c.len > 0 && c.len + len > self.max_bytes)
        {
            *guard = None;
            rotate(&self.dir)?;
            *guard = Some(open(&self.dir)?);
        }
        let Some(current) = guard.as_mut() else {
            return Ok(());
        };
        current.file.write_all(line.as_bytes())?;
        current.len += len;
        Ok(())
    }
}

impl Log for FileLog {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {:<5} {}: {}\r\n",
            time::now_utc(),
            record.level(),
            record.target(),
            record.args()
        );
        // Un journal qui échoue ne doit jamais faire tomber le résident.
        let _ = self.append(&line);
    }

    fn flush(&self) {}
}

/// Chemin du fichier `index` (0 = courant).
#[must_use]
pub fn file_path(dir: &Path, index: usize) -> PathBuf {
    if index == 0 {
        dir.join(format!("{NAME}.log"))
    } else {
        dir.join(format!("{NAME}.{index}.log"))
    }
}

fn open(dir: &Path) -> io::Result<Current> {
    fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(file_path(dir, 0))?;
    let len = file.metadata()?.len();
    Ok(Current { file, len })
}

/// `applinker.1.log` → `.2`, …, puis `applinker.log` → `.1` ; le plus ancien est écrasé.
fn rotate(dir: &Path) -> io::Result<()> {
    for index in (1..FILES).rev() {
        let from = file_path(dir, index - 1);
        if from.exists() {
            fs::rename(from, file_path(dir, index))?;
        }
    }
    Ok(())
}
