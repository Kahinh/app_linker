//! Liens web d'un dossier (#47) : navigateurs installés pour le choix, et « Tester ».

use serde::{Deserialize, Serialize};

use crate::picker::blocking;

/// Navigateur proposé : `id` est ce que la configuration retient.
#[derive(Debug, Serialize)]
pub struct Browser {
    id: String,
    name: String,
    exe: String,
}

/// Lien à ouvrir, tel que la page le décrit.
#[derive(Debug, Deserialize)]
pub struct LinkRequest {
    url: String,
    // Lu seulement par l'ouverture réelle des liens, propre à Windows.
    #[cfg_attr(not(windows), allow(dead_code))]
    browser: Option<String>,
}

#[cfg(windows)]
mod system {
    use applinker_platform::links::{Outcome, Request};

    use super::{Browser, LinkRequest};

    pub fn browsers() -> Vec<Browser> {
        applinker_platform::installed_browsers()
            .into_iter()
            .map(|b| Browser {
                id: b.id,
                name: b.name,
                exe: b.exe,
            })
            .collect()
    }

    pub fn open(links: &[LinkRequest], dedicated: bool) -> Outcome {
        let requests: Vec<Request<'_>> = links
            .iter()
            .map(|l| Request {
                url: &l.url,
                browser: l.browser.as_deref(),
            })
            .collect();
        applinker_platform::open_links(&requests, dedicated)
    }
}

#[cfg(not(windows))]
mod system {
    use applinker_platform::links::Outcome;

    use super::{Browser, LinkRequest};

    pub fn browsers() -> Vec<Browser> {
        Vec::new()
    }

    pub fn open(_: &[LinkRequest], _: bool) -> Outcome {
        Outcome::default()
    }
}

/// Navigateurs déclarés à Windows, lus à la demande.
#[tauri::command]
pub async fn installed_browsers() -> Result<Vec<Browser>, String> {
    blocking(system::browsers).await
}

/// « Tester » : ouvre les liens comme le fera le dossier. Renvoie les navigateurs introuvables.
///
/// # Errors
/// Adresse refusée (mêmes règles que la configuration) ou échec de lancement.
#[tauri::command]
pub async fn test_links(links: Vec<LinkRequest>, dedicated: bool) -> Result<Vec<String>, String> {
    if let Some(bad) = links
        .iter()
        .find(|l| !applinker_core::validate::is_allowed_uri(&l.url))
    {
        return Err(format!("adresse refusée : {}", bad.url));
    }
    let outcome = blocking(move || system::open(&links, dedicated)).await?;
    outcome.failure.map_or(Ok(outcome.missing), Err)
}
