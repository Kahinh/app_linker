//! Validation d'une configuration (`docs/spec.md` §3).

use std::collections::HashSet;
use std::fmt;

use crate::model::{App, AppId, Config, Folder, FolderId, LaunchTarget, Mode};

/// Une incohérence de configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    DuplicateApp(AppId),
    DuplicateFolder(FolderId),
    EmptyName,
    RelativeExePath(AppId),
    EmptyLaunchTarget(AppId),
    /// URI sans schéma ou à schéma dangereux (`file:`, `javascript:`, `data:`, `vbscript:`), règle R-L1.
    UnsafeUri(AppId),
    /// App lancée par URI ou AUMID sans `detect` : rien ne permettrait de la reconnaître.
    MissingDetection(AppId),
    /// Deux apps identiques (même cible, même signature) : l'une est un doublon de l'autre.
    DuplicateTarget {
        first: AppId,
        second: AppId,
    },
    UnknownItem {
        folder: FolderId,
        app: AppId,
    },
    DuplicateItem {
        folder: FolderId,
        app: AppId,
    },
    TooFewItems(FolderId),
    MissingMainApp(FolderId),
    MainAppNotInItems(FolderId),
    MainAppInGroup(FolderId),
    PolicyDoesNotFitMode(FolderId),
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateApp(a) => write!(f, "app « {} » définie deux fois", a.0),
            Self::DuplicateFolder(d) => write!(f, "dossier « {} » défini deux fois", d.0),
            Self::EmptyName => f.write_str("un nom est vide"),
            Self::RelativeExePath(a) => {
                write!(
                    f,
                    "app « {} » : le chemin de l'exécutable doit être absolu",
                    a.0
                )
            }
            Self::EmptyLaunchTarget(a) => write!(f, "app « {} » : rien à lancer", a.0),
            Self::UnsafeUri(a) => write!(f, "app « {} » : adresse refusée", a.0),
            Self::MissingDetection(a) => {
                write!(f, "app « {} » : indiquer le processus à surveiller", a.0)
            }
            Self::DuplicateTarget { first, second } => {
                write!(f, "app « {} » : identique à « {} »", second.0, first.0)
            }
            Self::UnknownItem { folder, app } => {
                write!(f, "dossier « {} » : app inconnue « {} »", folder.0, app.0)
            }
            Self::DuplicateItem { folder, app } => {
                write!(
                    f,
                    "dossier « {} » : app « {} » présente deux fois",
                    folder.0, app.0
                )
            }
            Self::TooFewItems(d) => {
                write!(f, "dossier « {} » : il faut au moins deux éléments", d.0)
            }
            Self::MissingMainApp(d) => write!(f, "dossier « {} » : app principale manquante", d.0),
            Self::MainAppNotInItems(d) => {
                write!(
                    f,
                    "dossier « {} » : l'app principale doit faire partie du dossier",
                    d.0
                )
            }
            Self::MainAppInGroup(d) => {
                write!(
                    f,
                    "dossier « {} » : un groupe n'a pas d'app principale",
                    d.0
                )
            }
            Self::PolicyDoesNotFitMode(d) => {
                write!(
                    f,
                    "dossier « {} » : option de fermeture incompatible avec le mode",
                    d.0
                )
            }
        }
    }
}

impl std::error::Error for ValidationError {}

/// Un chemin Windows absolu : `C:\…`, `\\serveur\…` ou commençant par une variable (`%LOCALAPPDATA%\…`).
#[must_use]
pub fn is_absolute_windows_path(p: &str) -> bool {
    let b = p.as_bytes();
    let drive =
        b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    drive || p.starts_with(r"\\") || (p.starts_with('%') && p[1..].contains('%'))
}

/// Schémas qui ouvrent un fichier, un script, une recherche ou un outil de Windows : refusés,
/// car une URI se lance sans confirmation à chaque déclenchement (R-L1, audit #128).
const DENIED_SCHEMES: [&str; 11] = [
    "file",
    "javascript",
    "data",
    "vbscript",
    "search",
    "search-ms",
    "shell",
    "hcp",
    "mk",
    "its",
    "ms-its",
];
/// Seuls schémas `ms-*` admis : la famille compte des gestionnaires détournables
/// (`ms-msdt`, `ms-appinstaller`, `ms-officecmd`…).
const ALLOWED_MS_SCHEMES: [&str; 2] = ["ms-settings", "ms-windows-store"];

/// Une URI d'app a un schéma, et ce schéma n'ouvre ni fichier, ni script, ni outil système (R-L1).
#[must_use]
pub fn is_allowed_uri(uri: &str) -> bool {
    let Some((scheme, _)) = uri.trim().split_once(':') else {
        return false;
    };
    let scheme = scheme.to_ascii_lowercase();
    let well_formed = scheme.len() > 1
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    let ms_denied = scheme.starts_with("ms-") && !ALLOWED_MS_SCHEMES.contains(&scheme.as_str());
    well_formed && !ms_denied && !DENIED_SCHEMES.contains(&scheme.as_str())
}

impl Config {
    /// Vérifie la cohérence de la configuration. Renvoie toutes les erreurs trouvées.
    ///
    /// # Errors
    /// La liste des incohérences, dans l'ordre de découverte.
    pub fn validate(&self) -> Result<(), Vec<ValidationError>> {
        let mut errors = Vec::new();
        let app_ids = self.check_apps(&mut errors);
        let mut folder_ids = HashSet::new();
        for folder in &self.folders {
            if !folder_ids.insert(&folder.id) {
                errors.push(ValidationError::DuplicateFolder(folder.id.clone()));
            }
            check_folder(folder, &app_ids, &mut errors);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Vérifie les apps et renvoie l'ensemble de leurs identifiants.
    fn check_apps(&self, errors: &mut Vec<ValidationError>) -> HashSet<&AppId> {
        let mut ids = HashSet::new();
        for (i, app) in self.apps.iter().enumerate() {
            if let Some(first) = self.apps[..i].iter().find(|o| same_app(o, app)) {
                errors.push(ValidationError::DuplicateTarget {
                    first: first.id.clone(),
                    second: app.id.clone(),
                });
            }
            if !ids.insert(&app.id) {
                errors.push(ValidationError::DuplicateApp(app.id.clone()));
            }
            if app.name.trim().is_empty() {
                errors.push(ValidationError::EmptyName);
            }
            match &app.launch {
                LaunchTarget::Exe { exe, .. } if !is_absolute_windows_path(exe) => {
                    errors.push(ValidationError::RelativeExePath(app.id.clone()));
                }
                LaunchTarget::Uri { uri: s } | LaunchTarget::Aumid { aumid: s }
                    if s.trim().is_empty() =>
                {
                    errors.push(ValidationError::EmptyLaunchTarget(app.id.clone()));
                }
                LaunchTarget::Uri { uri } if !is_allowed_uri(uri) => {
                    errors.push(ValidationError::UnsafeUri(app.id.clone()));
                }
                _ => {}
            }
            let by_shell = !matches!(app.launch, LaunchTarget::Exe { .. });
            if by_shell && app.detect.is_empty() {
                errors.push(ValidationError::MissingDetection(app.id.clone()));
            }
        }
        ids
    }
}

/// Même cible et même signature : Windows ignore la casse des chemins.
fn same_app(a: &App, b: &App) -> bool {
    let target = match (&a.launch, &b.launch) {
        (
            LaunchTarget::Exe { exe, args, .. },
            LaunchTarget::Exe {
                exe: exe2,
                args: args2,
                ..
            },
        ) => exe.eq_ignore_ascii_case(exe2) && args == args2,
        (x, y) => x == y,
    };
    let detect = a.detect.len() == b.detect.len()
        && a.detect
            .iter()
            .zip(&b.detect)
            .all(|(x, y)| x.eq_ignore_ascii_case(y));
    target && detect
}

fn check_folder(folder: &Folder, app_ids: &HashSet<&AppId>, errors: &mut Vec<ValidationError>) {
    let id = &folder.id;
    if folder.name.trim().is_empty() {
        errors.push(ValidationError::EmptyName);
    }
    let mut seen = HashSet::new();
    for item in &folder.items {
        if !app_ids.contains(item) {
            errors.push(ValidationError::UnknownItem {
                folder: id.clone(),
                app: item.clone(),
            });
        }
        if !seen.insert(item) {
            errors.push(ValidationError::DuplicateItem {
                folder: id.clone(),
                app: item.clone(),
            });
        }
    }
    if seen.len() < 2 {
        errors.push(ValidationError::TooFewItems(id.clone()));
    }
    match (folder.mode, &folder.main_app) {
        (Mode::Main, None) => errors.push(ValidationError::MissingMainApp(id.clone())),
        (Mode::Main, Some(main)) if !seen.contains(main) => {
            errors.push(ValidationError::MainAppNotInItems(id.clone()));
        }
        (Mode::Group, Some(_)) => errors.push(ValidationError::MainAppInGroup(id.clone())),
        _ => {}
    }
    if !folder.effective_close_policy().fits(folder.mode) {
        errors.push(ValidationError::PolicyDoesNotFitMode(id.clone()));
    }
}
