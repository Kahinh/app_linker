//! Apparence de Windows pour l'interface : couleur d'accent et disponibilité de Mica.

/// Accent système pour chaque thème, en `#RRGGBB`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accent {
    /// Thème clair : `AccentDark1`, comme WinUI.
    pub light: String,
    /// Thème sombre : `AccentLight2`.
    pub dark: String,
}

impl Accent {
    /// Lit la palette `AccentPalette` du registre : 8 couleurs RGBA, de `Light3` à `Dark3`.
    #[must_use]
    pub fn from_palette(palette: &[u8]) -> Option<Self> {
        let color = |index: usize| {
            let rgb = palette.get(index * 4..index * 4 + 3)?;
            Some(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]))
        };
        Some(Self {
            light: color(4)?,
            dark: color(1)?,
        })
    }
}

/// Première version de Windows 11 (Mica disponible).
pub const WINDOWS_11_BUILD: u32 = 22_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_gives_the_winui_shades() {
        let mut palette = vec![0u8; 32];
        palette[4..8].copy_from_slice(&[0x99, 0xEB, 0xFF, 0]); // Light2
        palette[16..20].copy_from_slice(&[0x00, 0x5F, 0xB8, 0]); // Dark1
        assert_eq!(
            Accent::from_palette(&palette),
            Some(Accent {
                light: "#005FB8".into(),
                dark: "#99EBFF".into()
            })
        );
        assert_eq!(
            Accent::from_palette(&palette[..16]),
            None,
            "palette tronquée"
        );
    }
}
