//! Contenu du mini-menu de la zone de notification (#174), construit depuis l'état du moteur.

use applinker_core::engine::Engine;
use applinker_core::{AppId, Folder, LaunchTarget};
use applinker_platform::flyout::{
    AppGlyph, FlyoutRow, FlyoutView, MAX_ROWS, Profiles, RowAction, Tone,
};
use applinker_platform::shell::TrayState;

use crate::menu::{self, FolderState};
use crate::strings::Strings;

/// Textes propres au mini-menu (glossaire : `docs/design/glossaire.md`).
#[derive(Debug, PartialEq, Eq)]
pub struct FlyoutStrings {
    pub title: &'static str,
    pub active: &'static str,
    pub paused: &'static str,
    pub error: &'static str,
    /// Dossiers ouverts : aucun, un, plusieurs (`{}` = nombre).
    pub open_none: &'static str,
    pub open_one: &'static str,
    pub open_many: &'static str,
    pub paused_banner: &'static str,
    pub error_banner: &'static str,
    /// Titre de section, déjà en capitales (aucune table Unicode de casse dans le résident).
    pub folders: &'static str,
    /// `{}` = nom du profil actif.
    pub profile: &'static str,
    /// `{}` puis `{}` : apps en cours, apps du dossier.
    pub running: &'static str,
    pub apps_one: &'static str,
    pub apps_many: &'static str,
    pub opening: &'static str,
    pub closing: &'static str,
    pub manual: &'static str,
    pub open: &'static str,
    pub close: &'static str,
    pub more_one: &'static str,
    pub more_many: &'static str,
    pub empty_title: &'static str,
    pub empty_body: &'static str,
    pub disabled_one: &'static str,
    pub disabled_many: &'static str,
}

pub const FR: FlyoutStrings = FlyoutStrings {
    title: "App Linker",
    active: "Actif",
    paused: "Suspendu",
    error: "Configuration illisible",
    open_none: "aucun dossier ouvert",
    open_one: "1 dossier ouvert",
    open_many: "{} dossiers ouverts",
    paused_banner: "App Linker est en pause : vos apps n'ouvrent plus leurs dossiers et rien n'est fermé.",
    error_banner: "La configuration est illisible. Ouvrez App Linker pour la corriger.",
    folders: "DOSSIERS",
    profile: "Profil : {}",
    running: "{} / {} en cours",
    apps_one: "1 app",
    apps_many: "{} apps",
    opening: "Ouverture…",
    closing: "Fermeture…",
    manual: "manuel",
    open: "Ouvrir",
    close: "Fermer",
    more_one: "1 autre dossier",
    more_many: "{} autres dossiers",
    empty_title: "Aucun dossier activé",
    empty_body: "Créez un dossier ou activez-en un dans App Linker.",
    disabled_one: "1 dossier désactivé",
    disabled_many: "{} dossiers désactivés",
};

pub const EN: FlyoutStrings = FlyoutStrings {
    title: "App Linker",
    active: "Active",
    paused: "Paused",
    error: "Configuration can't be read",
    open_none: "no folder open",
    open_one: "1 folder open",
    open_many: "{} folders open",
    paused_banner: "App Linker is paused: your apps no longer open their folders and nothing gets closed.",
    error_banner: "The configuration can't be read. Open App Linker to fix it.",
    folders: "FOLDERS",
    profile: "Profile: {}",
    running: "{} / {} running",
    apps_one: "1 app",
    apps_many: "{} apps",
    opening: "Opening…",
    closing: "Closing…",
    manual: "manual",
    open: "Open",
    close: "Close",
    more_one: "1 more folder",
    more_many: "{} more folders",
    empty_title: "No enabled folder",
    empty_body: "Create a folder or enable one in App Linker.",
    disabled_one: "1 folder disabled",
    disabled_many: "{} folders disabled",
};

/// Contenu du mini-menu pour l'état courant.
#[must_use]
pub fn view(engine: &Engine, strings: &Strings, state: TrayState, open: usize) -> FlyoutView {
    let f = strings.flyout;
    let paused = state == TrayState::Paused;
    let folders = &engine.config().folders;
    let shown: Vec<&Folder> = folders
        .iter()
        .filter(|folder| folder.enabled && !folder.items.is_empty())
        .collect();
    let (status, status_tone, banner) = status(f, state, open);
    let profiles = menu::profiles(engine);
    let active = profiles.iter().find(|p| p.active).map(|p| p.label.clone());
    FlyoutView {
        title: f.title.to_owned(),
        status,
        status_tone,
        paused,
        pause_label: if paused {
            strings.resume
        } else {
            strings.pause
        }
        .to_owned(),
        banner,
        section: f.folders.to_owned(),
        profiles: active.map(|name| Profiles {
            label: f.profile.replace("{}", &name),
            items: profiles,
        }),
        rows: shown
            .iter()
            .take(MAX_ROWS)
            .map(|folder| row(engine, f, folder, paused))
            .collect(),
        more: count(
            f.more_one,
            f.more_many,
            shown.len().saturating_sub(MAX_ROWS),
        ),
        empty: shown
            .is_empty()
            .then(|| (f.empty_title.to_owned(), f.empty_body.to_owned())),
        note: count(
            f.disabled_one,
            f.disabled_many,
            folders.iter().filter(|x| !x.enabled).count(),
        )
        .unwrap_or_default(),
        open_label: strings.open.to_owned(),
    }
}

/// Ligne d'état de l'en-tête, sa couleur, et le bandeau qui l'explique s'il le faut.
fn status(f: &FlyoutStrings, state: TrayState, open: usize) -> (String, Tone, Option<String>) {
    match state {
        TrayState::Active => {
            let open = count(f.open_one, f.open_many, open).unwrap_or_else(|| f.open_none.into());
            (format!("{} · {open}", f.active), Tone::Running, None)
        }
        TrayState::Paused => (
            f.paused.to_owned(),
            Tone::Warning,
            Some(f.paused_banner.to_owned()),
        ),
        TrayState::Error => (
            f.error.to_owned(),
            Tone::Critical,
            Some(f.error_banner.to_owned()),
        ),
    }
}

fn row(engine: &Engine, f: &FlyoutStrings, folder: &Folder, paused: bool) -> FlyoutRow {
    let total = folder.items.len();
    let (state, tone, action) = match menu::folder_state(engine, folder) {
        FolderState::Closed => (
            count(f.apps_one, f.apps_many, total).unwrap_or_default(),
            Tone::Neutral,
            Some(RowAction::Open),
        ),
        FolderState::Opening => (f.opening.to_owned(), Tone::Accent, None),
        FolderState::Partial { running, total } => (
            running_text(f, running, total),
            Tone::Warning,
            Some(RowAction::Close),
        ),
        FolderState::Open => (
            running_text(f, total, total),
            Tone::Running,
            Some(RowAction::Close),
        ),
        FolderState::Closing => (f.closing.to_owned(), Tone::Accent, None),
    };
    FlyoutRow {
        folder: folder.id.clone(),
        name: folder.name.clone(),
        apps: folder
            .items
            .iter()
            .take(3)
            .filter_map(|id| glyph(engine, id))
            .collect(),
        badge: (!folder.auto_launch).then(|| f.manual.to_owned()),
        state,
        tone,
        hotkey: folder.hotkey.clone().unwrap_or_default(),
        action_label: match action {
            Some(RowAction::Open) => f.open,
            _ => f.close,
        }
        .to_owned(),
        action,
        enabled: !paused,
    }
}

fn glyph(engine: &Engine, id: &AppId) -> Option<AppGlyph> {
    let app = engine.config().apps.iter().find(|a| &a.id == id)?;
    Some(AppGlyph {
        name: app.name.clone(),
        exe: match &app.launch {
            LaunchTarget::Exe { exe, .. } => Some(exe.clone()),
            LaunchTarget::Uri { .. } | LaunchTarget::Aumid { .. } => None,
        },
    })
}

fn running_text(f: &FlyoutStrings, running: usize, total: usize) -> String {
    f.running
        .replacen("{}", &running.to_string(), 1)
        .replacen("{}", &total.to_string(), 1)
}

/// Texte au singulier ou au pluriel ; `None` pour zéro.
fn count(one: &str, many: &str, n: usize) -> Option<String> {
    match n {
        0 => None,
        1 => Some(one.to_owned()),
        n => Some(many.replace("{}", &n.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_naturally_in_both_languages() {
        assert_eq!(count(FR.open_one, FR.open_many, 0), None);
        assert_eq!(
            count(FR.open_one, FR.open_many, 1).as_deref(),
            Some("1 dossier ouvert")
        );
        assert_eq!(
            count(EN.more_one, EN.more_many, 3).as_deref(),
            Some("3 more folders")
        );
        assert_eq!(running_text(&FR, 1, 2), "1 / 2 en cours");
    }
}
