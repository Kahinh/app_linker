//! Profils de configuration (#159) : plusieurs jeux indépendants d'apps, de liens et de dossiers
//! sur un même poste (bureau à trois écrans, portable seul…), un seul actif à la fois.
//!
//! Le profil actif vit à la racine de la configuration : le moteur, la validation et l'interface
//! n'en voient qu'un, et une configuration sans profil reste valable telle quelle (une version
//! antérieure d'App Linker y lit le profil actif). Les autres sont rangés dans `profiles`, où
//! l'entrée du profil actif ne garde que son nom.

use serde::{Deserialize, Serialize};

use crate::model::{App, Config, Folder, Link};

/// Identifiant d'un profil, unique dans la configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProfileId(pub String);

/// Un profil : son nom et, s'il n'est pas actif, son contenu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: ProfileId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<App>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<Folder>,
}

impl Profile {
    fn is_empty(&self) -> bool {
        self.apps.is_empty() && self.links.is_empty() && self.folders.is_empty()
    }
}

impl Config {
    /// Le profil actif ; `None` sans profils (un seul, implicite).
    #[must_use]
    pub fn active_profile(&self) -> Option<&Profile> {
        let id = self.active_profile.as_ref()?;
        self.profiles.iter().find(|p| &p.id == id)
    }

    /// Rend `id` actif : le contenu de la racine retourne dans l'entrée du profil quitté, celui de
    /// `id` passe à la racine. `false` (rien ne change) si `id` est inconnu ou déjà actif.
    pub fn switch_profile(&mut self, id: &ProfileId) -> bool {
        let Some(active) = self.active_profile.clone() else {
            return false;
        };
        let position = |id: &ProfileId| self.profiles.iter().position(|p| &p.id == id);
        let (Some(from), Some(to)) = (position(&active), position(id)) else {
            return false;
        };
        if from == to {
            return false;
        }
        let left = &mut self.profiles[from];
        left.apps = std::mem::take(&mut self.apps);
        left.links = std::mem::take(&mut self.links);
        left.folders = std::mem::take(&mut self.folders);
        let target = &mut self.profiles[to];
        self.apps = std::mem::take(&mut target.apps);
        self.links = std::mem::take(&mut target.links);
        self.folders = std::mem::take(&mut target.folders);
        self.active_profile = Some(id.clone());
        true
    }

    /// Le contenu d'un profil rangé, vu comme une configuration (pour le valider).
    #[must_use]
    pub fn profile_config(&self, profile: &Profile) -> Self {
        Self {
            schema_version: self.schema_version,
            settings: self.settings.clone(),
            apps: profile.apps.clone(),
            links: profile.links.clone(),
            folders: profile.folders.clone(),
            profiles: Vec::new(),
            active_profile: None,
        }
    }

    /// Profils mal formés : actif absent ou inconnu, identifiant en double, nom vide, contenu
    /// laissé dans l'entrée du profil actif.
    #[must_use]
    pub fn profiles_are_consistent(&self) -> bool {
        if self.profiles.is_empty() {
            return self.active_profile.is_none();
        }
        let mut ids = std::collections::HashSet::new();
        let unique = self.profiles.iter().all(|p| ids.insert(&p.id));
        let named = self.profiles.iter().all(|p| !p.name.trim().is_empty());
        unique && named && self.active_profile().is_some_and(Profile::is_empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppId, Mode};

    fn profile(id: &str, apps: &[&str]) -> Profile {
        Profile {
            id: ProfileId(id.into()),
            name: id.into(),
            apps: apps
                .iter()
                .map(|a| App::exe(a, &format!(r"C:\{a}.exe")))
                .collect(),
            links: Vec::new(),
            folders: Vec::new(),
        }
    }

    fn two_profiles() -> Config {
        Config {
            apps: vec![App::exe("bureau", r"C:\bureau.exe")],
            folders: vec![Folder {
                id: crate::FolderId("f".into()),
                name: "F".into(),
                mode: Mode::Group,
                main_app: None,
                items: vec![AppId("bureau".into())],
                enabled: true,
                auto_launch: true,
                close_policy: None,
                close_scope: None,
                close_delay_ms: None,
                links: Vec::new(),
                links_window: crate::LinksWindow::Dedicated,
                cascade: false,
                conditions: None,
                hotkey: None,
                placements: Vec::new(),
                foreground: None,
            }],
            profiles: vec![profile("trois", &[]), profile("portable", &["seul"])],
            active_profile: Some(ProfileId("trois".into())),
            ..Config::default()
        }
    }

    #[test]
    fn switching_swaps_contents_and_back() {
        let original = two_profiles();
        let mut config = original.clone();
        assert!(config.profiles_are_consistent());
        assert!(config.switch_profile(&ProfileId("portable".into())));
        assert_eq!(config.apps[0].id.0, "seul");
        assert!(config.folders.is_empty());
        assert_eq!(config.profiles[0].folders.len(), 1, "rangé dans son entrée");
        assert!(config.profiles_are_consistent());
        assert!(config.switch_profile(&ProfileId("trois".into())));
        assert_eq!(config, original);
    }

    #[test]
    fn unknown_or_active_profile_changes_nothing() {
        let mut config = two_profiles();
        assert!(!config.switch_profile(&ProfileId("trois".into())));
        assert!(!config.switch_profile(&ProfileId("x".into())));
        let mut single = Config::default();
        assert!(!single.switch_profile(&ProfileId("x".into())));
        assert_eq!(config, two_profiles());
        assert!(single.profiles_are_consistent());
    }

    #[test]
    fn malformed_profiles_are_detected() {
        let mut config = two_profiles();
        config.profiles[0].apps = vec![App::exe("x", r"C:\x.exe")];
        assert!(
            !config.profiles_are_consistent(),
            "contenu dans l'entrée active"
        );
        let mut config = two_profiles();
        config.profiles[1].id = ProfileId("trois".into());
        assert!(!config.profiles_are_consistent(), "identifiant en double");
        let mut config = two_profiles();
        config.active_profile = None;
        assert!(!config.profiles_are_consistent(), "aucun actif");
        let mut config = two_profiles();
        config.profiles[1].name = " ".into();
        assert!(!config.profiles_are_consistent(), "nom vide");
    }
}
