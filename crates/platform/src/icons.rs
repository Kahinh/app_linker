//! Icônes de la zone de notification, rendues depuis `docs/design/icons`
//! par `tools/render-tray-icons.js`, compactées sans perte (`tools/png-pack.js`) et intégrées au
//! binaire (≈ 11 Ko).

use crate::shell::TrayState;

/// Tailles disponibles, de 100 % à 200 % d'échelle.
pub const SIZES: [u32; 4] = [16, 20, 24, 32];

/// Barre des tâches claire (icône foncée) ou sombre (icône claire).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taskbar {
    Light,
    Dark,
}

/// Plus petite taille disponible couvrant `wanted` pixels (la plus grande sinon).
#[must_use]
pub fn best_size(wanted: u32) -> u32 {
    SIZES
        .iter()
        .copied()
        .find(|&s| s >= wanted)
        .unwrap_or(SIZES[SIZES.len() - 1])
}

/// PNG de l'icône pour cet état, ce thème et cette taille (voir [`best_size`]).
#[must_use]
pub fn png(state: TrayState, taskbar: Taskbar, size: u32) -> &'static [u8] {
    let index = SIZES.iter().position(|&s| s == size).unwrap_or(0);
    let set = match (state, taskbar) {
        (TrayState::Active, Taskbar::Light) => &ACTIVE_LIGHT,
        (TrayState::Active, Taskbar::Dark) => &ACTIVE_DARK,
        (TrayState::Paused, Taskbar::Light) => &PAUSED_LIGHT,
        (TrayState::Paused, Taskbar::Dark) => &PAUSED_DARK,
        (TrayState::Error, Taskbar::Light) => &ERROR_LIGHT,
        (TrayState::Error, Taskbar::Dark) => &ERROR_DARK,
    };
    set[index]
}

macro_rules! icon_set {
    ($name:ident, $file:literal) => {
        const $name: [&[u8]; 4] = [
            include_bytes!(concat!("../assets/tray/", $file, "-16.png")),
            include_bytes!(concat!("../assets/tray/", $file, "-20.png")),
            include_bytes!(concat!("../assets/tray/", $file, "-24.png")),
            include_bytes!(concat!("../assets/tray/", $file, "-32.png")),
        ];
    };
}

icon_set!(ACTIVE_LIGHT, "tray-active-light");
icon_set!(ACTIVE_DARK, "tray-active-dark");
icon_set!(PAUSED_LIGHT, "tray-paused-light");
icon_set!(PAUSED_DARK, "tray-paused-dark");
icon_set!(ERROR_LIGHT, "tray-error-light");
icon_set!(ERROR_DARK, "tray-error-dark");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_is_rounded_up_then_capped() {
        assert_eq!(best_size(16), 16);
        assert_eq!(best_size(18), 20);
        assert_eq!(best_size(24), 24);
        assert_eq!(best_size(40), 32);
    }

    #[test]
    fn every_icon_is_a_png() {
        for state in [TrayState::Active, TrayState::Paused, TrayState::Error] {
            for taskbar in [Taskbar::Light, Taskbar::Dark] {
                for size in SIZES {
                    assert!(png(state, taskbar, size).starts_with(b"\x89PNG"));
                }
            }
        }
    }

    #[test]
    fn themes_differ() {
        assert_ne!(
            png(TrayState::Active, Taskbar::Light, 16),
            png(TrayState::Active, Taskbar::Dark, 16)
        );
    }
}
