//! Position et taille de la fenêtre, mémorisées à la fermeture et rendues à l'ouverture (#62).
//! Une position qui ne serait plus attrapable (écran débranché, définition changée) est ignorée :
//! la fenêtre s'ouvre alors centrée.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{Monitor, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent};

/// Agrandir à l'affichage : `maximize` sur une fenêtre masquée l'afficherait avant la page.
static MAXIMIZE: AtomicBool = AtomicBool::new(false);

const FILE: &str = "ui-window.json";
/// Partie de la barre de titre qui doit rester visible pour déplacer la fenêtre.
const GRIP: (u32, u32) = (120, 32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

/// Zone de travail d'un écran (sans la barre des tâches), en pixels physiques.
#[derive(Debug, Clone, Copy)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Placement {
    /// Le haut de la fenêtre (barre de titre) est-il assez visible sur l'un des écrans ?
    #[must_use]
    pub fn reachable(&self, screens: &[Area]) -> bool {
        let grip_width = i64::from(self.width.min(GRIP.0));
        screens.iter().any(|s| {
            let left = i64::from(self.x).max(i64::from(s.x));
            let right = (i64::from(self.x) + i64::from(self.width))
                .min(i64::from(s.x) + i64::from(s.width));
            let top = i64::from(self.y).max(i64::from(s.y));
            let bottom =
                (i64::from(self.y) + i64::from(GRIP.1)).min(i64::from(s.y) + i64::from(s.height));
            right - left >= grip_width && bottom - top >= i64::from(GRIP.1)
        })
    }

    /// Agrandie, la fenêtre garde ses dimensions « normales » précédentes : la rétablir ne doit
    /// pas laisser une fenêtre de la taille de l'écran.
    #[must_use]
    pub fn keeping_normal_bounds(self, previous: Option<Self>) -> Self {
        match previous {
            Some(normal) if self.maximized => Self {
                maximized: true,
                ..normal
            },
            _ => self,
        }
    }
}

fn path() -> Option<PathBuf> {
    applinker_config::default_dir().map(|dir| dir.join(FILE))
}

fn load() -> Option<Placement> {
    let text = std::fs::read_to_string(path()?).ok()?;
    serde_json::from_str(&text).ok()
}

fn save(placement: &Placement) {
    let Some(path) = path() else { return };
    let written = serde_json::to_vec(placement)
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
            // Première ouverture, aucune configuration encore enregistrée : dossier à créer.
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, bytes).map_err(|e| e.to_string())
        });
    if let Err(e) = written {
        log::warn!("position de la fenêtre non enregistrée : {e}");
    }
}

fn area(monitor: &Monitor) -> Area {
    let work = monitor.work_area();
    Area {
        x: work.position.x,
        y: work.position.y,
        width: work.size.width,
        height: work.size.height,
    }
}

/// Rend la dernière position si elle est encore atteignable (fenêtre encore masquée).
pub fn restore(window: &WebviewWindow) {
    let Some(placement) = load() else { return };
    let screens: Vec<Area> = window
        .available_monitors()
        .map(|monitors| monitors.iter().map(area).collect())
        .unwrap_or_default();
    if !placement.reachable(&screens) {
        log::info!("position mémorisée hors des écrans : fenêtre centrée");
        return;
    }
    let applied = window
        .set_size(PhysicalSize::new(placement.width, placement.height))
        .and_then(|()| window.set_position(PhysicalPosition::new(placement.x, placement.y)));
    match applied {
        Ok(()) => MAXIMIZE.store(placement.maximized, Ordering::Relaxed),
        Err(e) => log::warn!("position mémorisée non appliquée : {e}"),
    }
}

/// À appeler juste après le premier affichage.
pub fn maximize_if_needed(window: &WebviewWindow) {
    if MAXIMIZE.swap(false, Ordering::Relaxed)
        && let Err(e) = window.maximize()
    {
        log::warn!("fenêtre non agrandie : {e}");
    }
}

/// Enregistre la position à la fermeture (une écriture, jamais pendant l'usage).
pub fn remember(window: &WebviewWindow) {
    let observed = window.clone();
    window.on_window_event(move |event| {
        if !matches!(event, WindowEvent::CloseRequested { .. }) {
            return;
        }
        if observed.is_minimized().unwrap_or(true) {
            return;
        }
        let (Ok(position), Ok(size)) = (observed.outer_position(), observed.inner_size()) else {
            return;
        };
        let now = Placement {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
            maximized: observed.is_maximized().unwrap_or(false),
        };
        save(&now.keeping_normal_bounds(load()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };
    const LEFT: Area = Area {
        x: -1280,
        y: 0,
        width: 1280,
        height: 984,
    };

    fn at(x: i32, y: i32) -> Placement {
        Placement {
            x,
            y,
            width: 960,
            height: 640,
            maximized: false,
        }
    }

    #[test]
    fn a_window_on_a_screen_is_reachable() {
        assert!(at(100, 100).reachable(&[SCREEN]));
        assert!(at(-900, 50).reachable(&[SCREEN, LEFT]), "écran de gauche");
    }

    #[test]
    fn a_maximized_window_keeps_its_normal_bounds() {
        let maximized = Placement {
            x: -8,
            y: -8,
            width: 1936,
            height: 1056,
            maximized: true,
        };
        let kept = maximized.keeping_normal_bounds(Some(at(100, 100)));
        assert_eq!(
            kept,
            Placement {
                maximized: true,
                ..at(100, 100)
            }
        );
        assert_eq!(maximized.keeping_normal_bounds(None), maximized);
        assert_eq!(at(5, 5).keeping_normal_bounds(Some(at(100, 100))), at(5, 5));
    }

    #[test]
    fn a_window_left_on_a_missing_screen_is_not() {
        assert!(
            !at(-900, 50).reachable(&[SCREEN]),
            "écran de gauche débranché"
        );
        assert!(
            !at(100, 1030).reachable(&[SCREEN]),
            "barre de titre sous l'écran"
        );
        assert!(
            !at(1850, 100).reachable(&[SCREEN]),
            "presque entièrement à droite"
        );
        assert!(!at(100, 100).reachable(&[]));
    }
}
