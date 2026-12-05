//! Services du poste pour le résident : ouvrir l'interface, enregistrer la configuration
//! et la mémoire des apps lancées, lancer la recherche de mise à jour.
//!
//! « Ouvrir » lance `applinker-ui.exe` (à côté du résident), créée à la demande et détruite
//! à sa fermeture ; à défaut, le dossier de configuration s'ouvre dans l'Explorateur.

use std::path::{Path, PathBuf};

use applinker_config::ConfigStore;
use applinker_core::{Config, FolderId, ProfileId};

use crate::launched;
use crate::resident::Host;

pub struct DesktopHost {
    pub config_dir: Option<PathBuf>,
}

impl Host for DesktopHost {
    fn open(&mut self) {
        if let Err(e) = self.spawn() {
            log::error!("ouverture de l'interface : {e}");
        }
    }

    fn set_folder_enabled(&mut self, folder: &FolderId, enabled: bool) -> Result<Config, String> {
        self.edit(|config| {
            let target = config
                .folders
                .iter_mut()
                .find(|f| &f.id == folder)
                .ok_or("dossier introuvable dans la configuration")?;
            target.enabled = enabled;
            Ok(())
        })
    }

    fn switch_profile(&mut self, profile: &ProfileId) -> Result<Config, String> {
        self.edit(|config| {
            if config.switch_profile(profile) {
                Ok(())
            } else {
                Err("profil introuvable ou déjà actif")
            }
        })
    }

    fn reload(&mut self) -> Result<Config, String> {
        let loaded = self.store()?.load().map_err(|e| e.to_string())?;
        if let Some(warning) = loaded.warning() {
            log::warn!("{warning}");
        }
        #[cfg(windows)]
        crate::sync_autostart(loaded.config.settings.start_with_windows);
        log::info!("configuration rechargée à la demande de l'interface");
        Ok(crate::expand(loaded.config))
    }

    fn check_update(&mut self) {
        // Build de développement : pas d'installation Velopack, rien à mettre à jour.
        if cfg!(debug_assertions) {
            return;
        }
        if let Err(e) = self.spawn_ui(&["--update"]) {
            log::error!("recherche de mise à jour : {e}");
        }
    }

    fn save_launched(&mut self, text: &str) {
        let Some(dir) = &self.config_dir else {
            return;
        };
        // Écrit à côté puis renommé : un arrêt brutal ne laisse pas un fichier tronqué.
        let path = dir.join(launched::FILE);
        let temp = path.with_extension("tmp");
        let written = std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(&temp, text))
            .and_then(|()| std::fs::rename(&temp, &path));
        if let Err(e) = written {
            log::error!("mémoire des apps lancées : {e}");
        }
    }
}

impl DesktopHost {
    /// Mémoire laissée par l'exécution précédente (vide si absente ou illisible).
    pub fn load_launched(&self) -> String {
        let Some(dir) = &self.config_dir else {
            return String::new();
        };
        let path = dir.join(launched::FILE);
        // Quelques centaines d'octets par app lancée : un fichier anormal n'est pas lu.
        let small = std::fs::metadata(&path).is_ok_and(|m| m.len() <= 64 * 1024);
        if small {
            std::fs::read_to_string(&path).unwrap_or_default()
        } else {
            String::new()
        }
    }

    /// Modifie la configuration relue sur disque (une modification faite à la main depuis le
    /// démarrage est conservée), l'enregistre et renvoie celle à appliquer.
    fn edit(
        &self,
        change: impl FnOnce(&mut Config) -> Result<(), &'static str>,
    ) -> Result<Config, String> {
        let mut store = self.store()?;
        let mut config = store.load().map_err(|e| e.to_string())?.config;
        change(&mut config)?;
        store.save(&config).map_err(|e| e.to_string())?;
        Ok(crate::expand(config))
    }

    fn store(&self) -> Result<ConfigStore, String> {
        let dir = self
            .config_dir
            .as_ref()
            .ok_or("dossier de configuration inconnu")?;
        Ok(ConfigStore::new(dir))
    }

    /// Lance l'interface avec `args` ; `false` si elle est absente.
    fn spawn_ui(&self, args: &[&str]) -> std::io::Result<bool> {
        let ui = std::env::current_exe()?.with_file_name("applinker-ui.exe");
        if !ui.is_file() {
            return Ok(false);
        }
        start(&ui, args)?;
        Ok(true)
    }

    fn spawn(&self) -> std::io::Result<()> {
        // L'interface se signale elle-même si elle est déjà ouverte (instance unique côté UI).
        if self.spawn_ui(&[])? {
            return Ok(());
        }
        let Some(dir) = &self.config_dir else {
            return Ok(());
        };
        std::fs::create_dir_all(dir)?;
        start(&applinker_platform::explorer(), &[&dir.to_string_lossy()])
    }
}

/// Lance un programme sans le suivre.
#[cfg(windows)]
fn start(exe: &Path, args: &[&str]) -> std::io::Result<()> {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    applinker_platform::spawn(&exe.to_string_lossy(), &args).map_err(std::io::Error::other)
}

#[cfg(not(windows))]
fn start(exe: &Path, args: &[&str]) -> std::io::Result<()> {
    std::process::Command::new(exe).args(args).spawn().map(drop)
}
