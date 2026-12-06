//! Modèle de configuration : apps, dossiers, modes et options de fermeture.
//!
//! Sémantique : `docs/spec.md` §2–3. Les noms JSON sont en `camelCase`.

use serde::{Deserialize, Serialize};

use crate::placement::Placement;
use crate::profile::{Profile, ProfileId};
use crate::trigger::Conditions;

/// Version du schéma de configuration produite par ce code.
pub const SCHEMA_VERSION: u32 = 2;

/// Identifiant d'une app, unique dans la configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AppId(pub String);

/// Identifiant d'un dossier, unique dans la configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FolderId(pub String);

/// Identifiant d'un lien web, unique dans la configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LinkId(pub String);

/// Un site ouvert dans un navigateur (#46). Cible uniquement : il ne déclenche jamais un
/// dossier et n'est jamais fermé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub id: LinkId,
    pub url: String,
    /// Libellé affiché ; l'adresse sinon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Navigateur installé (clé `StartMenuInternet`, ex. `FIREFOX.EXE`) ; absent : celui de Windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
}

/// Où s'ouvrent les liens d'un dossier.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LinksWindow {
    /// Une nouvelle fenêtre par navigateur, réservée au dossier.
    #[default]
    Dedicated,
    /// Des onglets dans la fenêtre courante du navigateur.
    Existing,
}

/// Comment lancer une app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, rename_all = "camelCase")]
pub enum LaunchTarget {
    /// Exécutable de bureau.
    Exe {
        exe: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        args: Vec<String>,
        #[serde(
            default,
            rename = "workingDir",
            skip_serializing_if = "Option::is_none"
        )]
        working_dir: Option<String>,
    },
    /// URI ou protocole (`steam://rungameid/…`).
    Uri { uri: String },
    /// App du Microsoft Store, par son AppUserModelID.
    Aumid { aumid: String },
}

/// Une app gérée : ce qu'on lance et ce qu'on surveille.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct App {
    pub id: AppId,
    pub name: String,
    pub launch: LaunchTarget,
    /// Noms ou chemins d'image à surveiller. Vide : l'exécutable de lancement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub detect: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub start_minimized: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub launch_delay_ms: u32,
    #[serde(default = "default_grace_ms")]
    pub grace_ms: u32,
    /// Une instance ouverte par App Linker qui ne se ferme pas d'elle-même est arrêtée (après le
    /// délai si elle a une fenêtre, tout de suite sinon) : fermer le dossier ferme l'app (#182).
    /// Désactivable par app ; une app ouverte par l'utilisateur n'est jamais arrêtée.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub force_kill: bool,
    /// Correspondance sur le seul nom d'image (apps à dossier versionné).
    #[serde(default, skip_serializing_if = "is_false")]
    pub match_by_name: bool,
    /// L'app peut démarrer sans fenêtre (directement dans la zone de notification).
    #[serde(default, skip_serializing_if = "is_false")]
    pub starts_without_window: bool,
}

impl App {
    /// App avec les options par défaut (fenêtre de grâce de 30 s, arrêt si elle ne se ferme pas).
    #[must_use]
    pub fn new(id: &str, name: &str, launch: LaunchTarget) -> Self {
        Self {
            id: AppId(id.to_owned()),
            name: name.to_owned(),
            launch,
            detect: Vec::new(),
            start_minimized: false,
            launch_delay_ms: 0,
            grace_ms: default_grace_ms(),
            force_kill: true,
            match_by_name: false,
            starts_without_window: false,
        }
    }

    /// App de bureau lancée par son exécutable, sans argument.
    #[must_use]
    pub fn exe(id: &str, exe: &str) -> Self {
        let launch = LaunchTarget::Exe {
            exe: exe.to_owned(),
            args: Vec::new(),
            working_dir: None,
        };
        Self::new(id, id, launch)
    }
}

/// Mode d'un dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Ouvrir l'une des apps ouvre les autres.
    Group,
    /// L'app principale ouvre les autres, pas l'inverse.
    Main,
}

/// Quand fermer les apps d'un dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClosePolicy {
    /// Mode App principale : fermer la principale ferme les apps liées.
    WithMain,
    /// Mode Groupe : fermer n'importe quelle app ferme tout le groupe.
    AnyApp,
    /// Mode Groupe : fermer quand plus aucune app ouverte par l'utilisateur ne tourne.
    LastTrigger,
    /// Ne jamais fermer automatiquement.
    Never,
}

impl ClosePolicy {
    /// Indique si la politique a un sens pour ce mode.
    #[must_use]
    pub fn fits(self, mode: Mode) -> bool {
        match self {
            Self::WithMain => mode == Mode::Main,
            Self::AnyApp | Self::LastTrigger => mode == Mode::Group,
            Self::Never => true,
        }
    }
}

/// Quelles apps fermer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseScope {
    /// Seulement ce qu'App Linker a ouvert.
    OpenedByAppLinker,
    /// Aussi les apps ouvertes par l'utilisateur (fermeture propre, jamais forcée).
    All,
}

/// Un dossier d'apps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
    pub mode: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_app: Option<AppId>,
    pub items: Vec<AppId>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Ses déclencheurs l'ouvrent d'eux-mêmes ; sinon seulement « Ouvrir le dossier » (interface,
    /// menu de l'icône, raccourci) l'ouvre (#169).
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub auto_launch: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_policy: Option<ClosePolicy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_scope: Option<CloseScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_delay_ms: Option<u32>,
    /// Liens ouverts à chaque activation, après les apps (#46).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LinkId>,
    #[serde(default, skip_serializing_if = "is_dedicated")]
    pub links_window: LinksWindow,
    /// Les apps qu'App Linker ouvre pour ce dossier peuvent déclencher d'autres dossiers (#66).
    #[serde(default, skip_serializing_if = "is_false")]
    pub cascade: bool,
    /// Conditions pour qu'un déclencheur active le dossier (#66).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditions: Option<Conditions>,
    /// Raccourci clavier global qui ouvre ou ferme le dossier (`Ctrl+Alt+D`, #66).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    /// Écran, zone et état de ses fenêtres à l'ouverture (#69).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placements: Vec<Placement>,
    /// App mise au premier plan une fois tout ouvert et placé (#160).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground: Option<AppId>,
}

impl Folder {
    /// Politique de fermeture effective (défaut selon le mode).
    #[must_use]
    pub fn effective_close_policy(&self) -> ClosePolicy {
        self.close_policy.unwrap_or(match self.mode {
            Mode::Main => ClosePolicy::WithMain,
            Mode::Group => ClosePolicy::AnyApp,
        })
    }

    /// Périmètre de fermeture effectif (`All` par défaut pour `AnyApp`).
    #[must_use]
    pub fn effective_close_scope(&self) -> CloseScope {
        self.close_scope
            .unwrap_or(match self.effective_close_policy() {
                ClosePolicy::AnyApp => CloseScope::All,
                _ => CloseScope::OpenedByAppLinker,
            })
    }

    /// Délai avant fermeture effectif.
    #[must_use]
    pub fn effective_close_delay_ms(&self, settings: &Settings) -> u32 {
        self.close_delay_ms.unwrap_or(settings.close_delay_ms)
    }
}

/// Réglages généraux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_true")]
    pub start_with_windows: bool,
    /// Notification Windows quand une app ne s'ouvre pas ou n'est pas détectée.
    #[serde(default = "default_true")]
    pub notify_errors: bool,
    #[serde(default = "default_close_delay_ms")]
    pub close_delay_ms: u32,
    #[serde(default = "default_language")]
    pub language: String,
    /// Lancer les éléments manquants d'un dossier déjà actif au démarrage d'App Linker.
    #[serde(default, skip_serializing_if = "is_false")]
    pub launch_on_startup_reconcile: bool,
    /// Chercher une mise à jour au démarrage d'App Linker et l'installer (ADR 0002).
    #[serde(default = "default_true")]
    pub check_for_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_with_windows: true,
            notify_errors: true,
            close_delay_ms: default_close_delay_ms(),
            language: default_language(),
            launch_on_startup_reconcile: false,
            check_for_updates: true,
        }
    }
}

/// Configuration complète.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub schema_version: u32,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub apps: Vec<App>,
    #[serde(default)]
    pub folders: Vec<Folder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Profils (#159), dans l'ordre d'affichage ; vide : un seul profil, implicite. Le contenu du
    /// profil actif est à la racine (`crate::profile`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<ProfileId>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            settings: Settings::default(),
            apps: Vec::new(),
            folders: Vec::new(),
            links: Vec::new(),
            profiles: Vec::new(),
            active_profile: None,
        }
    }
}

impl Config {
    /// Recherche une app par identifiant.
    #[must_use]
    pub fn app(&self, id: &AppId) -> Option<&App> {
        self.apps.iter().find(|a| &a.id == id)
    }

    /// Recherche un lien par identifiant.
    #[must_use]
    pub fn link(&self, id: &LinkId) -> Option<&Link> {
        self.links.iter().find(|l| &l.id == id)
    }

    /// Recherche un dossier par identifiant.
    #[must_use]
    pub fn folder(&self, id: &FolderId) -> Option<&Folder> {
        self.folders.iter().find(|f| &f.id == id)
    }
}

fn default_true() -> bool {
    true
}
fn default_grace_ms() -> u32 {
    30_000
}
fn default_close_delay_ms() -> u32 {
    5_000
}
fn default_language() -> String {
    "system".to_owned()
}
#[allow(clippy::trivially_copy_pass_by_ref)] // signature imposée par serde
fn is_false(b: &bool) -> bool {
    !*b
}
#[allow(clippy::trivially_copy_pass_by_ref)] // signature imposée par serde
fn is_true(b: &bool) -> bool {
    *b
}
#[allow(clippy::trivially_copy_pass_by_ref)] // signature imposée par serde
fn is_dedicated(w: &LinksWindow) -> bool {
    *w == LinksWindow::Dedicated
}
#[allow(clippy::trivially_copy_pass_by_ref)] // signature imposée par serde
fn is_zero(n: &u32) -> bool {
    *n == 0
}
