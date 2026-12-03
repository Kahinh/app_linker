//! Ouverture de l'interface : `applinker-ui.exe` à côté du résident, sinon le dossier
//! de configuration dans l'Explorateur (tant que l'interface n'existe pas, V0.4).

use std::path::PathBuf;
use std::process::Command;

use crate::resident::Opener;

pub struct UiOpener {
    pub config_dir: Option<PathBuf>,
}

impl Opener for UiOpener {
    fn open(&mut self) {
        if let Err(e) = self.spawn() {
            log::error!("ouverture de l'interface : {e}");
        }
    }
}

impl UiOpener {
    fn spawn(&self) -> std::io::Result<()> {
        let ui = std::env::current_exe()?.with_file_name("applinker-ui.exe");
        if ui.is_file() {
            // L'interface se signale elle-même si elle est déjà ouverte (instance unique côté UI).
            return Command::new(ui).spawn().map(drop);
        }
        let Some(dir) = &self.config_dir else {
            return Ok(());
        };
        std::fs::create_dir_all(dir)?;
        Command::new("explorer.exe").arg(dir).spawn().map(drop)
    }
}
