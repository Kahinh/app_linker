//! Textes du menu de notification (glossaire : `docs/design/glossaire.md`).

use crate::flyout::{self, FlyoutStrings};

/// Textes dans une langue.
#[derive(Debug, PartialEq, Eq)]
pub struct Strings {
    pub open: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,
    pub quit: &'static str,
    /// Question posée à la désinstallation (réponse par défaut : conserver).
    pub uninstall_question: &'static str,
    /// Actions sur un dossier (`{}` = nom du dossier) ; en cours : grisées.
    pub open_folder: &'static str,
    pub close_folder: &'static str,
    pub opening_folder: &'static str,
    pub closing_folder: &'static str,
    /// Sous-menu des cases « Activé ».
    pub enabled_folders: &'static str,
    /// Sous-menu des profils (#159).
    pub profiles: &'static str,
    pub tooltip_active: &'static str,
    pub tooltip_paused: &'static str,
    pub tooltip_error: &'static str,
    /// Info-bulle avec des dossiers ouverts : un, puis plusieurs (`{}` = nombre).
    pub tooltip_open_one: &'static str,
    pub tooltip_open_many: &'static str,
    /// Notifications (`{}` = nom de l'app ou nombre d'apps).
    pub launch_failed: &'static str,
    pub not_detected: &'static str,
    pub not_detected_body: &'static str,
    pub several_failed: &'static str,
    pub several_failed_body: &'static str,
    /// Au lancement qui suit un plantage (rapport local, #64).
    pub crashed: &'static str,
    pub crashed_body: &'static str,
    /// Liens d'un dossier (`{}` = nom du dossier) : échec, ou navigateur choisi introuvable.
    pub links_failed: &'static str,
    pub links_fallback: &'static str,
    /// `{}` = noms des navigateurs introuvables.
    pub links_fallback_body: &'static str,
    /// Raccourci global refusé par Windows (`{}` = raccourcis).
    pub hotkey_taken: &'static str,
    pub hotkey_taken_body: &'static str,
    /// Mini-menu de la zone de notification (#174).
    pub flyout: &'static FlyoutStrings,
}

impl Strings {
    /// Info-bulle de l'icône : l'état, et le nombre de dossiers ouverts quand tout va bien.
    #[must_use]
    pub fn tooltip(&self, base: &'static str, open_folders: usize) -> String {
        match open_folders {
            0 => base.to_owned(),
            1 => self.tooltip_open_one.to_owned(),
            n => self.tooltip_open_many.replace("{}", &n.to_string()),
        }
    }
}

pub const FR: Strings = Strings {
    open: "Ouvrir App Linker",
    pause: "Suspendre",
    resume: "Reprendre",
    quit: "Quitter",
    uninstall_question: "Supprimer aussi vos dossiers, réglages et journaux d'App Linker ?\n\nChoisissez Non pour les retrouver si vous réinstallez App Linker.",
    open_folder: "Ouvrir {}",
    close_folder: "Fermer {}",
    opening_folder: "Ouverture de {}…",
    closing_folder: "Fermeture de {}…",
    enabled_folders: "Dossiers activés",
    profiles: "Profil",
    tooltip_active: "App Linker",
    tooltip_paused: "App Linker — suspendu",
    tooltip_error: "App Linker — configuration illisible",
    tooltip_open_one: "App Linker — 1 dossier ouvert",
    tooltip_open_many: "App Linker — {} dossiers ouverts",
    launch_failed: "« {} » ne s'est pas ouverte",
    not_detected: "« {} » n'a pas été détectée",
    not_detected_body: "Elle a été lancée, mais App Linker ne la voit pas. Vérifiez le processus à surveiller dans l'app.",
    several_failed: "{} apps ne se sont pas ouvertes",
    several_failed_body: "Ouvrez App Linker pour voir lesquelles.",
    crashed: "App Linker s'est arrêté de façon inattendue",
    crashed_body: "Un rapport est enregistré sur cet ordinateur. Pour le joindre à un signalement : Paramètres › Exporter le diagnostic.",
    links_failed: "Les liens de « {} » ne se sont pas ouverts",
    links_fallback: "Liens de « {} » ouverts dans le navigateur par défaut",
    links_fallback_body: "Navigateur introuvable : {}. Choisissez-en un autre dans App Linker.",
    hotkey_taken: "Raccourci indisponible",
    hotkey_taken_body: "{} est déjà utilisé par une autre app. Choisissez-en un autre dans App Linker.",
    flyout: &flyout::FR,
};

pub const EN: Strings = Strings {
    open: "Open App Linker",
    pause: "Pause",
    resume: "Resume",
    quit: "Quit",
    uninstall_question: "Also delete your App Linker folders, settings and logs?\n\nChoose No to find them again if you reinstall App Linker.",
    open_folder: "Open {}",
    close_folder: "Close {}",
    opening_folder: "Opening {}…",
    closing_folder: "Closing {}…",
    enabled_folders: "Enabled folders",
    profiles: "Profile",
    tooltip_active: "App Linker",
    tooltip_paused: "App Linker — paused",
    tooltip_error: "App Linker — configuration can't be read",
    tooltip_open_one: "App Linker — 1 folder open",
    tooltip_open_many: "App Linker — {} folders open",
    launch_failed: "\"{}\" didn't open",
    not_detected: "\"{}\" wasn't detected",
    not_detected_body: "It was started, but App Linker can't see it. Check the process to watch in the app.",
    several_failed: "{} apps didn't open",
    several_failed_body: "Open App Linker to see which ones.",
    crashed: "App Linker stopped unexpectedly",
    crashed_body: "A report was saved on this computer. To attach it to a bug report: Settings › Export diagnostics.",
    links_failed: "The links of “{}” didn't open",
    links_fallback: "Links of “{}” opened in the default browser",
    links_fallback_body: "Browser not found: {}. Choose another one in App Linker.",
    hotkey_taken: "Shortcut unavailable",
    hotkey_taken_body: "{} is already used by another app. Choose another one in App Linker.",
    flyout: &flyout::EN,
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

    #[test]
    fn tooltip_counts_open_folders() {
        assert_eq!(FR.tooltip(FR.tooltip_active, 0), "App Linker");
        assert_eq!(
            FR.tooltip(FR.tooltip_active, 1),
            "App Linker — 1 dossier ouvert"
        );
        assert_eq!(
            EN.tooltip(EN.tooltip_active, 3),
            "App Linker — 3 folders open"
        );
    }
}
