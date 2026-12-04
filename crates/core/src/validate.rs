//! Validation d'une configuration (`docs/spec.md` §3).

use std::collections::HashSet;
use std::fmt;

use crate::model::{App, AppId, Config, Folder, FolderId, LaunchTarget, LinkId, Mode};
use crate::placement::{Placement, PlacementTarget};
use crate::profile::ProfileId;
use crate::trigger::{Hotkey, cascade_cycles};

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
    /// Au moins une app (le déclencheur) et deux éléments en tout, apps et liens.
    TooFewItems(FolderId),
    DuplicateLink(LinkId),
    /// Adresse vide ou à schéma refusé (R-L1).
    UnsafeLink(LinkId),
    UnknownLink {
        folder: FolderId,
        link: LinkId,
    },
    DuplicateLinkInFolder {
        folder: FolderId,
        link: LinkId,
    },
    MissingMainApp(FolderId),
    MainAppNotInItems(FolderId),
    MainAppInGroup(FolderId),
    PolicyDoesNotFitMode(FolderId),
    /// Plage horaire vide ou hors de la journée, jour hors de 1–7 (#66).
    InvalidConditions(FolderId),
    /// Raccourci illisible ou sans Ctrl, Alt ni Win (#66).
    InvalidHotkey(FolderId),
    /// Raccourci déjà pris par un dossier précédent.
    DuplicateHotkey(FolderId),
    /// Cascade qui revient au dossier (#66).
    CascadeCycle(FolderId),
    /// Placement d'une app hors du dossier, de liens absents, en double, ou zone hors écran (#69).
    InvalidPlacement(FolderId),
    /// App au premier plan hors du dossier (#160).
    InvalidForeground(FolderId),
    /// Profils mal formés : actif inconnu, identifiant en double, nom vide (#159).
    InvalidProfiles,
    /// Incohérence dans un profil rangé (#159).
    InProfile(ProfileId, Box<ValidationError>),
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
            Self::TooFewItems(d)
            | Self::MissingMainApp(d)
            | Self::MainAppNotInItems(d)
            | Self::MainAppInGroup(d)
            | Self::PolicyDoesNotFitMode(d)
            | Self::InvalidConditions(d)
            | Self::InvalidHotkey(d)
            | Self::DuplicateHotkey(d)
            | Self::CascadeCycle(d)
            | Self::InvalidPlacement(d)
            | Self::InvalidForeground(d) => {
                write!(f, "dossier « {} » : {}", d.0, self.folder_problem())
            }
            Self::DuplicateLink(l) => write!(f, "lien « {} » défini deux fois", l.0),
            Self::UnsafeLink(l) => write!(f, "lien « {} » : adresse refusée", l.0),
            Self::UnknownLink { folder, link } => {
                write!(f, "dossier « {} » : lien inconnu « {} »", folder.0, link.0)
            }
            Self::InvalidProfiles => f.write_str("profils incohérents"),
            Self::InProfile(p, e) => write!(f, "profil « {} » : {e}", p.0),
            Self::DuplicateLinkInFolder { folder, link } => write!(
                f,
                "dossier « {} » : lien « {} » présent deux fois",
                folder.0, link.0
            ),
        }
    }
}

impl ValidationError {
    /// Problème propre à la composition ou aux options d'un dossier.
    fn folder_problem(&self) -> &'static str {
        match self {
            Self::TooFewItems(_) => "il faut au moins une app et deux éléments",
            Self::MissingMainApp(_) => "app principale manquante",
            Self::MainAppNotInItems(_) => "l'app principale doit faire partie du dossier",
            Self::MainAppInGroup(_) => "un groupe n'a pas d'app principale",
            Self::PolicyDoesNotFitMode(_) => "option de fermeture incompatible avec le mode",
            Self::InvalidConditions(_) => "conditions d'ouverture invalides",
            Self::InvalidHotkey(_) => "raccourci invalide (il faut Ctrl, Alt ou Win et une touche)",
            Self::DuplicateHotkey(_) => "raccourci déjà utilisé par un autre dossier",
            Self::CascadeCycle(_) => "la cascade revient à ce dossier",
            Self::InvalidPlacement(_) => "placement de fenêtre invalide",
            Self::InvalidForeground(_) => "l'app au premier plan doit faire partie du dossier",
            _ => "configuration invalide",
        }
    }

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
        let link_ids = self.check_links(&mut errors);
        let mut folder_ids = HashSet::new();
        for folder in &self.folders {
            if !folder_ids.insert(&folder.id) {
                errors.push(ValidationError::DuplicateFolder(folder.id.clone()));
            }
            check_folder(folder, &app_ids, &mut errors);
            check_folder_links(folder, &link_ids, &mut errors);
            check_placements(folder, &mut errors);
        }
        self.check_triggers(&mut errors);
        self.check_profiles(&mut errors);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Profils bien formés, et chaque profil rangé valable une fois rendu actif (#159).
    fn check_profiles(&self, errors: &mut Vec<ValidationError>) {
        if !self.profiles_are_consistent() {
            errors.push(ValidationError::InvalidProfiles);
        }
        for profile in &self.profiles {
            if Some(&profile.id) == self.active_profile.as_ref() {
                continue;
            }
            if let Err(found) = self.profile_config(profile).validate() {
                errors.extend(
                    found
                        .into_iter()
                        .map(|e| ValidationError::InProfile(profile.id.clone(), Box::new(e))),
                );
            }
        }
    }

    /// Conditions, raccourcis et cascade (#66).
    fn check_triggers(&self, errors: &mut Vec<ValidationError>) {
        let mut hotkeys = HashSet::new();
        for folder in &self.folders {
            if folder.conditions.as_ref().is_some_and(|c| !c.is_valid()) {
                errors.push(ValidationError::InvalidConditions(folder.id.clone()));
            }
            if let Some(text) = &folder.hotkey {
                match Hotkey::parse(text) {
                    None => errors.push(ValidationError::InvalidHotkey(folder.id.clone())),
                    Some(key) if !hotkeys.insert(key) => {
                        errors.push(ValidationError::DuplicateHotkey(folder.id.clone()));
                    }
                    Some(_) => {}
                }
            }
        }
        errors.extend(
            cascade_cycles(self)
                .into_iter()
                .map(ValidationError::CascadeCycle),
        );
    }

    /// Vérifie les liens (#46) et renvoie l'ensemble de leurs identifiants.
    fn check_links(&self, errors: &mut Vec<ValidationError>) -> HashSet<&LinkId> {
        let mut ids = HashSet::new();
        for link in &self.links {
            if !ids.insert(&link.id) {
                errors.push(ValidationError::DuplicateLink(link.id.clone()));
            }
            if !is_allowed_uri(&link.url) {
                errors.push(ValidationError::UnsafeLink(link.id.clone()));
            }
        }
        ids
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

fn check_folder_links(
    folder: &Folder,
    link_ids: &HashSet<&LinkId>,
    errors: &mut Vec<ValidationError>,
) {
    let mut seen = HashSet::new();
    for link in &folder.links {
        if !link_ids.contains(link) {
            errors.push(ValidationError::UnknownLink {
                folder: folder.id.clone(),
                link: link.clone(),
            });
        }
        if !seen.insert(link) {
            errors.push(ValidationError::DuplicateLinkInFolder {
                folder: folder.id.clone(),
                link: link.clone(),
            });
        }
    }
}

/// Placements (#69) et premier plan (#160) : seulement des éléments du dossier, une fois chacun.
fn check_placements(folder: &Folder, errors: &mut Vec<ValidationError>) {
    let mut seen = HashSet::new();
    let fits = |p: &Placement| match &p.target {
        PlacementTarget::App(app) => folder.items.contains(app),
        PlacementTarget::Links => !folder.links.is_empty(),
    };
    if folder
        .placements
        .iter()
        .any(|p| !fits(p) || !p.zone.is_valid() || !seen.insert(&p.target))
    {
        errors.push(ValidationError::InvalidPlacement(folder.id.clone()));
    }
    if folder
        .foreground
        .as_ref()
        .is_some_and(|app| !folder.items.contains(app))
    {
        errors.push(ValidationError::InvalidForeground(folder.id.clone()));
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
    if seen.is_empty() || seen.len() + folder.links.len() < 2 {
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
