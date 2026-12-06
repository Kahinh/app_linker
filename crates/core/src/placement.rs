//! Placement des fenêtres (#69, #160) : sur quel écran, dans quelle zone et dans quel état
//! s'ouvre chaque élément d'un dossier, et quelle app finit au premier plan.
//!
//! Pur : géométrie en pixels physiques, l'écran étant décrit par sa zone de travail
//! (hors barre des tâches). L'application est faite par `platform` à l'apparition des fenêtres.

use serde::{Deserialize, Serialize};

use crate::model::AppId;

/// Où placer une fenêtre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub target: PlacementTarget,
    /// Écran (identifiant stable de Windows) ; absent ou débranché : l'écran principal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    pub zone: Zone,
    #[serde(default, skip_serializing_if = "is_normal")]
    pub state: WindowState,
}

/// Fenêtre placée : celle d'une app du dossier, ou la fenêtre de liens (une par navigateur).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlacementTarget {
    App(AppId),
    Links,
}

/// Zone de l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Zone {
    Full,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftThird,
    CenterThird,
    RightThird,
    /// En millièmes de la zone de travail (capture de la disposition actuelle).
    Custom {
        x: u16,
        y: u16,
        w: u16,
        h: u16,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowState {
    #[default]
    Normal,
    Maximized,
    Minimized,
    /// Fenêtre masquée : l'app reste joignable par son icône de la zone de notification.
    Hidden,
}

/// Rectangle en pixels physiques (bords gauche et haut inclus).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

const WHOLE: i64 = 1000;

impl Zone {
    /// Part de la zone de travail, en millièmes : (x, y, largeur, hauteur).
    #[must_use]
    pub fn fractions(self) -> (u16, u16, u16, u16) {
        const HALF: u16 = 500;
        const THIRD: u16 = 333;
        match self {
            Self::Full => (0, 0, 1000, 1000),
            Self::Left => (0, 0, HALF, 1000),
            Self::Right => (HALF, 0, HALF, 1000),
            Self::Top => (0, 0, 1000, HALF),
            Self::Bottom => (0, HALF, 1000, HALF),
            Self::TopLeft => (0, 0, HALF, HALF),
            Self::TopRight => (HALF, 0, HALF, HALF),
            Self::BottomLeft => (0, HALF, HALF, HALF),
            Self::BottomRight => (HALF, HALF, HALF, HALF),
            Self::LeftThird => (0, 0, THIRD, 1000),
            Self::CenterThird => (THIRD, 0, 1000 - 2 * THIRD, 1000),
            Self::RightThird => (1000 - THIRD, 0, THIRD, 1000),
            Self::Custom { x, y, w, h } => (x, y, w, h),
        }
    }

    /// Bien formée : dans l'écran et d'une taille utile.
    #[must_use]
    pub fn is_valid(self) -> bool {
        let (x, y, w, h) = self.fractions();
        w >= 50
            && h >= 50
            && u32::from(x) + u32::from(w) <= 1000
            && u32::from(y) + u32::from(h) <= 1000
    }

    /// Rectangle de la zone dans `work`. Les bords tombent sur des pixels entiers et deux zones
    /// voisines se touchent sans se chevaucher (moitiés d'un écran impair, tiers).
    #[must_use]
    pub fn rect(self, work: Rect) -> Rect {
        let (x, y, w, h) = self.fractions();
        let at = |origin: i32, size: i32, part: u16| {
            let offset = i64::from(size) * i64::from(part) / WHOLE;
            origin + i32::try_from(offset).unwrap_or(0)
        };
        let left = at(work.x, work.w, x);
        let top = at(work.y, work.h, y);
        let right = at(work.x, work.w, x + w);
        let bottom = at(work.y, work.h, y + h);
        Rect {
            x: left,
            y: top,
            w: right - left,
            h: bottom - top,
        }
    }

    /// Zone personnalisée qui décrit `window` dans `work` (capture), bornée à l'écran.
    #[must_use]
    pub fn of(window: Rect, work: Rect) -> Self {
        let part = |offset: i32, size: i32| {
            let value = i64::from(offset.max(0)) * WHOLE / i64::from(size.max(1));
            u16::try_from(value.clamp(0, WHOLE)).unwrap_or(0)
        };
        let x = part(window.x - work.x, work.w).min(950);
        let y = part(window.y - work.y, work.h).min(950);
        let w = part(window.w, work.w).clamp(50, 1000 - x);
        let h = part(window.h, work.h).clamp(50, 1000 - y);
        Self::Custom { x, y, w, h }
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // signature imposée par serde
fn is_normal(s: &WindowState) -> bool {
    *s == WindowState::Normal
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: -1921,
        y: 0,
        w: 1921,
        h: 1040,
    };

    #[test]
    fn halves_and_thirds_tile_the_work_area_without_gaps() {
        let left = Zone::Left.rect(SCREEN);
        let right = Zone::Right.rect(SCREEN);
        assert_eq!(left.x, SCREEN.x);
        assert_eq!(left.x + left.w, right.x, "jointive");
        assert_eq!(right.x + right.w, SCREEN.x + SCREEN.w);
        let thirds = [Zone::LeftThird, Zone::CenterThird, Zone::RightThird].map(|z| z.rect(SCREEN));
        assert_eq!(thirds[0].x + thirds[0].w, thirds[1].x);
        assert_eq!(thirds[1].x + thirds[1].w, thirds[2].x);
        assert_eq!(thirds[2].x + thirds[2].w, SCREEN.x + SCREEN.w);
        assert_eq!(Zone::BottomRight.rect(SCREEN).y, 520);
        assert_eq!(Zone::Full.rect(SCREEN), SCREEN);
    }

    #[test]
    fn a_captured_window_comes_back_where_it_was() {
        let window = Rect {
            x: -1921 + 480,
            y: 104,
            w: 960,
            h: 520,
        };
        let zone = Zone::of(window, SCREEN);
        assert!(zone.is_valid());
        let back = zone.rect(SCREEN);
        assert!(
            (back.x - window.x).abs() <= 2 && (back.w - window.w).abs() <= 2,
            "{back:?}"
        );
        let off = Zone::of(
            Rect {
                x: 5000,
                y: -50,
                w: 10,
                h: 99999,
            },
            SCREEN,
        );
        assert!(off.is_valid(), "hors écran : ramenée dedans ({off:?})");
        assert!(
            !Zone::Custom {
                x: 900,
                y: 0,
                w: 200,
                h: 500
            }
            .is_valid()
        );
    }
}
