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
    /// Dossier de départ relatif : il serait résolu depuis le dossier du résident (#141).
    RelativeWorkingDir(AppId),
    EmptyLaunchTarget(AppId),
    /// AUMID hors de `[A-Za-z0-9._!-]` ou contenant `..` : `shell:AppsFolder\…` ouvrirait autre chose (#141).
    InvalidAumid(AppId),
    /// `.bat` / `.cmd` avec arguments : `cmd.exe` réinterprète la ligne (classe « BatBadBut », #141).
    ScriptWithArguments(AppId),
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
            Self::RelativeExePath(a)
            | Self::RelativeWorkingDir(a)
            | Self::EmptyLaunchTarget(a)
            | Self::UnsafeUri(a)
            | Self::InvalidAumid(a)
            | Self::ScriptWithArguments(a)
            | Self::MissingDetection(a) => write!(f, "app « {} » : {}", a.0, self.app_problem()),
            Self::DuplicateApp(a) => write!(f, "app « {} » définie deux fois", a.0),
            Self::DuplicateFolder(d) => write!(f, "dossier « {} » défini deux fois", d.0),
            Self::EmptyName => f.write_str("un nom est vide"),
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

impl ValidationError {
    /// Problème propre à la cible de lancement d'une app.
    fn app_problem(&self) -> &'static str {
        match self {
            Self::RelativeExePath(_) => "le chemin de l'exécutable doit être absolu",
            Self::RelativeWorkingDir(_) => "le dossier de départ doit être absolu",
            Self::EmptyLaunchTarget(_) => "rien à lancer",
            Self::UnsafeUri(_) => "adresse refusée",
            Self::InvalidAumid(_) => "identifiant d'app du Store invalide",
            Self::ScriptWithArguments(_) => {
                "un script .bat ou .cmd ne peut pas recevoir d'arguments"
            }
            Self::MissingDetection(_) => "indiquer le processus à surveiller",
            _ => "configuration invalide",
        }
    }
}

impl std::error::Error for ValidationError {}

/// Un chemin Windows absolu : `C:\…`, `\\serveur\…` ou commençant par une variable (`%LOCALAPPDATA%\…`).
#[must_use]
pub fn is_absolute_windows_path(p: &str) -> bool {
    is_rooted_windows_path(p) || (p.starts_with('%') && p[1..].contains('%'))
}

/// Un chemin Windows enraciné, variables déjà développées : `C:\…` ou `\\serveur\…`.
/// Une variable inconnue reste telle quelle et rendrait le chemin relatif (#141).
#[must_use]
pub fn is_rooted_windows_path(p: &str) -> bool {
    let b = p.as_bytes();
    let drive =
        b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    drive || p.starts_with(r"\\")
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
            if let Some(error) = launch_error(&app.launch) {
                errors.push(error(app.id.clone()));
            }
            let by_shell = !matches!(app.launch, LaunchTarget::Exe { .. });
            if by_shell && app.detect.is_empty() {
                errors.push(ValidationError::MissingDetection(app.id.clone()));
            }
        }
        ids
    }
}

/// Ce qui rend une cible de lancement inutilisable ou dangereuse.
fn launch_error(launch: &LaunchTarget) -> Option<fn(AppId) -> ValidationError> {
    match launch {
        LaunchTarget::Exe { exe, .. } if !is_absolute_windows_path(exe) => {
            Some(ValidationError::RelativeExePath)
        }
        LaunchTarget::Exe {
            working_dir: Some(dir),
            ..
        } if !dir.trim().is_empty() && !is_absolute_windows_path(dir) => {
            Some(ValidationError::RelativeWorkingDir)
        }
        LaunchTarget::Exe { exe, args, .. } if is_script(exe) && !args.is_empty() => {
            Some(ValidationError::ScriptWithArguments)
        }
        LaunchTarget::Uri { uri: s } | LaunchTarget::Aumid { aumid: s } if s.trim().is_empty() => {
            Some(ValidationError::EmptyLaunchTarget)
        }
        LaunchTarget::Uri { uri } if !is_allowed_uri(uri) => Some(ValidationError::UnsafeUri),
        LaunchTarget::Aumid { aumid } if !is_valid_aumid(aumid) => {
            Some(ValidationError::InvalidAumid)
        }
        _ => None,
    }
}

/// Script exécuté par `cmd.exe` quand `CreateProcessW` le lance.
#[must_use]
pub fn is_script(exe: &str) -> bool {
    let ext = exe.rsplit_once('.').map_or("", |(_, e)| e);
    ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd")
}

/// AUMID d'app empaquetée (`Famille_hash!App`) : rien qui puisse sortir de `shell:AppsFolder`.
#[must_use]
pub fn is_valid_aumid(aumid: &str) -> bool {
    !aumid.is_empty()
        && !aumid.contains("..")
        && aumid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '!' | '-'))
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
