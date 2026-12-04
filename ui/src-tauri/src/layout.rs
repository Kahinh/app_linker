//! Disposition des fenêtres d'un dossier (#69) : écrans pour l'éditeur, capture de l'existant.

use applinker_core::placement::{WindowState, Zone};
use serde::Serialize;

use crate::picker::blocking;

/// Rectangle d'écran, en pixels physiques.
#[derive(Debug, Serialize)]
pub struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// Écran tel que Windows le dispose.
#[derive(Debug, Serialize)]
pub struct Display {
    id: String,
    name: String,
    primary: bool,
    bounds: Area,
    work: Area,
}

/// Disposition actuelle d'une app : au format de la configuration.
#[derive(Debug, Serialize)]
pub struct Captured {
    display: String,
    zone: Zone,
    state: WindowState,
}

#[cfg(windows)]
mod system {
    use applinker_core::placement::{Rect, Zone};

    use super::{Area, Captured, Display};

    fn area(r: Rect) -> Area {
        Area {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    }

    pub fn displays() -> Vec<Display> {
        applinker_platform::displays()
            .into_iter()
            .map(|d| Display {
                id: d.id,
                name: d.name,
                primary: d.primary,
                bounds: area(d.bounds),
                work: area(d.work),
            })
            .collect()
    }

    pub fn capture(names: &[String]) -> Option<Captured> {
        let (display, rect, state) = applinker_platform::window_layout(names)?;
        Some(Captured {
            zone: Zone::of(rect, display.work),
            display: display.id,
            state,
        })
    }
}

#[cfg(not(windows))]
mod system {
    use super::{Captured, Display};

    pub fn displays() -> Vec<Display> {
        Vec::new()
    }

    pub fn capture(_: &[String]) -> Option<Captured> {
        None
    }
}

/// Écrans branchés, lus à la demande.
#[tauri::command]
pub async fn displays() -> Result<Vec<Display>, String> {
    blocking(system::displays).await
}

/// « Capturer la disposition actuelle » : pour chaque app (ses noms d'image), l'écran, la zone et
/// l'état de sa fenêtre ouverte ; `None` si elle n'en a pas.
#[tauri::command]
pub async fn capture_layout(apps: Vec<Vec<String>>) -> Result<Vec<Option<Captured>>, String> {
    blocking(move || {
        apps.iter()
            .map(|names| {
                let names: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
                system::capture(&names)
            })
            .collect()
    })
    .await
}
