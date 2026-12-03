//! Textes du menu de notification (glossaire : `docs/design/glossaire.md`).

/// Textes dans une langue.
#[derive(Debug, PartialEq, Eq)]
pub struct Strings {
    pub open: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,
    pub quit: &'static str,
    pub open_folder: &'static str,
    pub close_folder: &'static str,
    pub enabled: &'static str,
    pub tooltip_active: &'static str,
    pub tooltip_paused: &'static str,
    pub tooltip_error: &'static str,
}

pub const FR: Strings = Strings {
    open: "Ouvrir App Linker",
    pause: "Suspendre",
    resume: "Reprendre",
    quit: "Quitter",
    open_folder: "Ouvrir le dossier",
    close_folder: "Fermer le dossier",
    enabled: "Activé",
    tooltip_active: "App Linker",
    tooltip_paused: "App Linker — suspendu",
    tooltip_error: "App Linker — configuration illisible",
};

pub const EN: Strings = Strings {
    open: "Open App Linker",
    pause: "Pause",
    resume: "Resume",
    quit: "Quit",
    open_folder: "Open folder",
    close_folder: "Close folder",
    enabled: "On",
    tooltip_active: "App Linker",
    tooltip_paused: "App Linker — paused",
    tooltip_error: "App Linker — configuration can't be read",
};

/// Choisit la langue : réglage explicite (`fr`, `en`) ou langue du système.
#[must_use]
pub fn select(language: &str, system_is_french: bool) -> &'static Strings {
    match language {
        "fr" => &FR,
        "en" => &EN,
        _ if system_is_french => &FR,
        _ => &EN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_language_wins_over_system() {
        assert_eq!(select("en", true), &EN);
        assert_eq!(select("fr", false), &FR);
        assert_eq!(select("system", true), &FR);
        assert_eq!(select("system", false), &EN);
    }
}
