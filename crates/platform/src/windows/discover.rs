//! « Détecter le bon processus » (#117) : lance l'app, puis observe les processus qui
//! apparaissent. Appelé par l'interface seulement, à la demande de l'utilisateur ; l'observation
//! s'arrête au plus tard après [`OBSERVE_MS`], plus tôt quand une nouvelle fenêtre est restée
//! ouverte [`SETTLE_MS`]. Rien n'est surveillé en dehors.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use applinker_core::LaunchTarget;
use applinker_core::engine::ProcessKey;

use super::catalog::app_window_pids;
use super::launch::{LaunchError, launch};
use super::process::snapshot;
use crate::discover::{OBSERVE_MS, SETTLE_MS, Seen, rank};

const STEP: Duration = Duration::from_secs(1);

/// Lance `target` (variables déjà développées) et renvoie les exécutables qui sont
/// vraisemblablement l'app, du plus probable au moins probable.
///
/// # Errors
/// Le lancement a échoué : rien n'a été observé.
pub fn discover_process(target: &LaunchTarget) -> Result<Vec<String>, LaunchError> {
    let before: HashSet<ProcessKey> = keys();
    let launched = launch(target, false)?
        .map(|p| p.image)
        .or_else(|| match target {
            LaunchTarget::Exe { exe, .. } => Some(exe.clone()),
            _ => None,
        });
    let start = Instant::now();
    let mut seen: Vec<(ProcessKey, Seen)> = Vec::new();
    let mut window_since: Option<Instant> = None;
    while start.elapsed() < Duration::from_millis(OBSERVE_MS) {
        std::thread::sleep(STEP);
        let windowed = app_window_pids();
        let mut new_window = false;
        for process in snapshot(|_| true).unwrap_or_default() {
            if before.contains(&process.key) {
                continue;
            }
            let has_window = windowed.contains(&process.key.pid);
            new_window |= has_window && Some(&process.image) != launched.as_ref();
            match seen.iter_mut().find(|(k, _)| *k == process.key) {
                Some((_, s)) => s.windowed |= has_window,
                None => {
                    let order = seen.len();
                    seen.push((
                        process.key,
                        Seen {
                            image: process.image,
                            windowed: has_window,
                            order,
                        },
                    ));
                }
            }
        }
        if !new_window {
            window_since = None;
        } else if window_since.get_or_insert_with(Instant::now).elapsed()
            >= Duration::from_millis(SETTLE_MS)
        {
            break;
        }
    }
    let seen: Vec<Seen> = seen.into_iter().map(|(_, s)| s).collect();
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    Ok(rank(&seen, launched.as_deref(), &root))
}

fn keys() -> HashSet<ProcessKey> {
    snapshot(|_| true)
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.key)
        .collect()
}
