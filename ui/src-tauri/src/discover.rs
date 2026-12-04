//! « Détecter le bon processus » (#117) : lance l'app et propose l'exécutable qui reste ouvert.
//! Observation bornée (30 s au plus) dans ce processus, à la demande : le résident n'y est pour
//! rien et rien n'est surveillé ensuite.

use applinker_core::LaunchTarget;
use serde::Serialize;

use crate::picker::blocking;

/// Exécutable proposé : son nom (ce que retient « Processus à surveiller ») et son chemin.
#[derive(Debug, Serialize)]
pub struct Candidate {
    name: String,
    path: String,
}

#[cfg(windows)]
fn observe(target: &LaunchTarget) -> Result<Vec<String>, String> {
    applinker_platform::discover_process(target).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn observe(_: &LaunchTarget) -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

/// Lance l'app puis renvoie les exécutables apparus, du plus probable au moins probable.
///
/// # Errors
/// Lancement refusé ou impossible (mêmes règles qu'au déclenchement d'un dossier).
#[tauri::command]
pub async fn discover_process(mut launch: LaunchTarget) -> Result<Vec<Candidate>, String> {
    // Chemins développés comme au lancement par le résident.
    launch.expand(&|name| std::env::var(name).ok());
    let found = blocking(move || observe(&launch)).await??;
    Ok(found
        .into_iter()
        .map(|path| Candidate {
            name: path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned(),
            path,
        })
        .collect())
}
