//! Placement des fenêtres d'un dossier (#69, #160) : partie pure (choix de l'écran, rectangle).
//! L'application aux fenêtres est dans `windows::placement`.

use applinker_core::placement::{Placement, Rect, WindowState};

/// Un écran tel que Windows le dispose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// Identifiant stable (chemin d'interface du moniteur) : survit au rebranchement et à
    /// l'ordre de détection, contrairement au numéro.
    pub id: String,
    pub name: String,
    pub primary: bool,
    /// Écran entier, en pixels physiques.
    pub bounds: Rect,
    /// Zone de travail (hors barre des tâches).
    pub work: Rect,
}

/// Fenêtre à placer : celles des processus de ces noms d'image (minuscules, ex. `discord.exe`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub names: Vec<String>,
    pub placement: Placement,
    /// Une fenêtre déjà ouverte est placée tout de suite (app déjà lancée). Faux pour la fenêtre
    /// de liens : on attend la nouvelle, sans toucher aux fenêtres du navigateur déjà ouvertes.
    pub reuse: bool,
    /// Attente maximale de la fenêtre, en millisecondes.
    pub wait_ms: u32,
}

/// Où va la fenêtre : rectangle sur l'écran choisi, ou sur l'écran principal s'il est absent
/// (portable débranché). Le booléen dit si l'écran voulu manquait.
#[must_use]
pub fn resolve(placement: &Placement, displays: &[Display]) -> Option<(Rect, WindowState, bool)> {
    let wanted = placement
        .display
        .as_ref()
        .and_then(|id| displays.iter().find(|d| d.id.eq_ignore_ascii_case(id)));
    let missing = placement.display.is_some() && wanted.is_none();
    let display = wanted
        .or_else(|| displays.iter().find(|d| d.primary))
        .or_else(|| displays.first())?;
    Some((placement.zone.rect(display.work), placement.state, missing))
}

/// Nom de fichier en minuscules (`C:\…\Discord.exe` → `discord.exe`).
#[must_use]
pub fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use applinker_core::placement::{PlacementTarget, Zone};

    use super::*;

    fn display(id: &str, primary: bool, x: i32) -> Display {
        let rect = Rect {
            x,
            y: 0,
            w: 1920,
            h: 1080,
        };
        Display {
            id: id.into(),
            name: id.into(),
            primary,
            bounds: rect,
            work: Rect { h: 1040, ..rect },
        }
    }

    #[test]
    fn a_missing_display_falls_back_to_the_primary() {
        let displays = [display("PRINCIPAL", true, 0), display("HAUT", false, 1920)];
        let mut placement = Placement {
            target: PlacementTarget::Links,
            display: Some("haut".into()),
            zone: Zone::Right,
            state: WindowState::Normal,
        };
        let (rect, _, missing) =
            resolve(&placement, &displays).unwrap_or((displays[0].work, WindowState::Normal, true));
        assert_eq!((rect.x, rect.w, missing), (1920 + 960, 960, false));
        placement.display = Some("DÉBRANCHÉ".into());
        let (rect, _, missing) = resolve(&placement, &displays).unwrap_or((
            displays[1].work,
            WindowState::Normal,
            false,
        ));
        assert_eq!((rect.x, missing), (960, true));
        assert_eq!(resolve(&placement, &[]), None);
        assert_eq!(file_name(r"C:\Apps\Discord.EXE"), "discord.exe");
    }
}
