//! Rapport de plantage local (#64) : écrit à côté des journaux, jamais envoyé.
//!
//! Une panique écrit `crash-<horodatage>.txt` (version, message et emplacement, pile, dernières
//! lignes du journal) avant l'arrêt. Au lancement suivant, le résident repère le rapport qu'il
//! n'a pas encore signalé (`crash.seen`) et le dit une fois à l'utilisateur.

use std::backtrace::Backtrace;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{file_path, time};

/// Rapports conservés : les plus anciens sont effacés.
pub const KEEP: usize = 5;
/// Lignes du journal recopiées dans le rapport (« derniers événements »).
const TAIL_LINES: usize = 40;
const PREFIX: &str = "crash-";
const SEEN: &str = "crash.seen";

/// Écrit un rapport à chaque panique de `program`, dans `dir` (dossier de ses journaux).
/// À installer après `init` : la panique est aussi consignée dans le journal.
pub fn install(dir: PathBuf, program: &'static str, version: String) {
    std::panic::set_hook(Box::new(move |info| {
        let at = time::now_utc();
        let thread = std::thread::current().name().unwrap_or("?").to_owned();
        let text = report(&Report {
            program,
            version: &version,
            at: &at,
            thread: &thread,
            panic: &info.to_string(),
            backtrace: &Backtrace::force_capture().to_string(),
            recent: &recent_lines(&dir),
        });
        log::error!("arrêt inattendu ({thread}) : {info}");
        // Rien d'autre à faire si le disque refuse : l'arrêt suit de toute façon.
        let _ = write(&dir, &at, &text);
    }));
}

/// Contenu d'un rapport.
pub struct Report<'a> {
    pub program: &'a str,
    pub version: &'a str,
    pub at: &'a str,
    pub thread: &'a str,
    pub panic: &'a str,
    pub backtrace: &'a str,
    pub recent: &'a str,
}

/// Texte du rapport : lisible tel quel, à joindre à une issue.
#[must_use]
pub fn report(r: &Report) -> String {
    format!(
        "Rapport de plantage d'App Linker — rien n'a été envoyé.\r\n\r\n\
         Programme : {} {}\r\nHeure (UTC) : {}\r\nSystème : {} {}\r\nThread : {}\r\n\r\n\
         {}\r\n\r\nPile :\r\n{}\r\n\r\nDerniers événements du journal :\r\n{}",
        r.program,
        r.version,
        r.at,
        std::env::consts::OS,
        std::env::consts::ARCH,
        r.thread,
        r.panic.trim_end(),
        r.backtrace.trim_end(),
        r.recent
    )
}

/// Dernières lignes du journal courant (vide s'il n'existe pas).
fn recent_lines(dir: &Path) -> String {
    let text = fs::read_to_string(file_path(dir, 0)).unwrap_or_default();
    tail(&text, TAIL_LINES)
}

/// Les `n` dernières lignes de `text`.
#[must_use]
pub fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(n);
    let mut out = lines[start..].join("\r\n");
    if !out.is_empty() {
        out.push_str("\r\n");
    }
    out
}

/// Nom de fichier triable chronologiquement, sans caractère interdit sous Windows.
fn file_name(at: &str) -> String {
    let stamp: String = at
        .split('.')
        .next()
        .unwrap_or(at)
        .chars()
        .map(|c| if c == ':' { '-' } else { c })
        .collect();
    format!("{PREFIX}{stamp}Z.txt")
}

/// Enregistre un rapport et efface les plus anciens au-delà de [`KEEP`].
///
/// # Errors
/// Écriture impossible (disque plein, droits).
pub fn write(dir: &Path, at: &str, text: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(file_name(at));
    fs::write(&path, text)?;
    let reports = reports(dir);
    for old in reports.iter().take(reports.len().saturating_sub(KEEP)) {
        let _ = fs::remove_file(old);
    }
    Ok(path)
}

/// Rapports de `dir`, du plus ancien au plus récent.
#[must_use]
pub fn reports(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_report(path))
        .collect();
    found.sort();
    found
}

fn is_report(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with(PREFIX) && n.ends_with(".txt"))
}

/// Rapport le plus récent, s'il n'a pas encore été signalé ; il est alors marqué comme vu.
/// Lu une seule fois, au démarrage.
#[must_use]
pub fn take_unseen(dir: &Path) -> Option<PathBuf> {
    let newest = reports(dir).pop()?;
    let name = newest.file_name()?.to_str()?.to_owned();
    let seen = fs::read_to_string(dir.join(SEEN)).unwrap_or_default();
    if name.as_str() <= seen.trim() {
        return None;
    }
    if let Err(e) = fs::write(dir.join(SEEN), &name) {
        log::warn!("rapport de plantage non marqué comme vu : {e}");
    }
    Some(newest)
}

#[cfg(test)]
#[path = "crash_tests.rs"]
mod tests;
