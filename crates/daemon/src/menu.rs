//! Entrées du menu de notification consacrées aux dossiers (#129) : une action directe par
//! dossier activé, choisie d'après l'état observé de ses apps, pas d'après le dernier clic.

use applinker_core::Folder;
use applinker_core::engine::{Engine, FolderPhase};
use applinker_platform::shell::{FolderAction, FolderItem, FolderToggle, ProfileItem};

use crate::strings::Strings;

/// État d'un dossier tel que le montre le menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderState {
    /// Aucune de ses apps ne tourne.
    Closed,
    /// Un lancement est programmé ou attend sa détection.
    Opening,
    /// Une partie seulement de ses apps tourne.
    Partial { running: usize, total: usize },
    /// Toutes ses apps tournent.
    Open,
    /// App Linker attend la fin des apps qu'il a demandé de fermer.
    Closing,
}

#[must_use]
pub fn folder_state(engine: &Engine, folder: &Folder) -> FolderState {
    if engine.phase(&folder.id) == FolderPhase::Closing {
        return FolderState::Closing;
    }
    if folder.items.iter().any(|app| engine.is_launching(app)) {
        return FolderState::Opening;
    }
    let total = folder.items.len();
    match folder
        .items
        .iter()
        .filter(|app| engine.is_running(app))
        .count()
    {
        0 => FolderState::Closed,
        running if running == total => FolderState::Open,
        running => FolderState::Partial { running, total },
    }
}

/// Actions directes : « Ouvrir » un dossier fermé ou partiel (ne lance que ce qui manque),
/// « Fermer » un dossier ouvert ou partiel. Un dossier désactivé ou vide n'en a pas ; tout est
/// grisé pendant une suspension, puisque le moteur ignore alors les actions manuelles.
#[must_use]
pub fn actions(engine: &Engine, strings: &Strings) -> Vec<FolderItem> {
    let usable = !engine.is_paused();
    let mut items = Vec::new();
    for (rank, folder) in engine.config().folders.iter().enumerate() {
        if !folder.enabled || folder.items.is_empty() {
            continue;
        }
        let mut push = |action, template: &str, status: String, enabled: bool| {
            items.push(FolderItem {
                rank,
                action,
                label: template.replace("{}", &folder.name),
                status,
                enabled: enabled && usable,
            });
        };
        match folder_state(engine, folder) {
            FolderState::Closed => {
                push(FolderAction::Open, strings.open_folder, String::new(), true)
            }
            FolderState::Opening => {
                push(
                    FolderAction::Open,
                    strings.opening_folder,
                    String::new(),
                    false,
                );
            }
            FolderState::Partial { running, total } => {
                push(
                    FolderAction::Open,
                    strings.open_folder,
                    format!("{running}/{total}"),
                    true,
                );
                push(
                    FolderAction::Close,
                    strings.close_folder,
                    String::new(),
                    true,
                );
            }
            FolderState::Open => push(
                FolderAction::Close,
                strings.close_folder,
                String::new(),
                true,
            ),
            FolderState::Closing => {
                push(
                    FolderAction::Close,
                    strings.closing_folder,
                    String::new(),
                    false,
                );
            }
        }
    }
    items
}

/// Une case « Activé » par dossier, au rang de la configuration.
#[must_use]
pub fn toggles(engine: &Engine) -> Vec<FolderToggle> {
    engine
        .config()
        .folders
        .iter()
        .map(|f| FolderToggle {
            folder: f.id.clone(),
            label: f.name.clone(),
            enabled: f.enabled,
        })
        .collect()
}

/// Profils dans l'ordre de la configuration, l'actif coché (#159) ; aucun s'il n'y en a qu'un.
#[must_use]
pub fn profiles(engine: &Engine) -> Vec<ProfileItem> {
    let config = engine.config();
    config
        .profiles
        .iter()
        .map(|p| ProfileItem {
            profile: p.id.clone(),
            label: p.name.clone(),
            active: config.active_profile.as_ref() == Some(&p.id),
        })
        .collect()
}
