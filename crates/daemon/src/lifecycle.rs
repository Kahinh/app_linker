//! Étapes d'installation de Velopack (#34) : l'installateur lance `applinker.exe` avec
//! `--veloapp-<étape> <version>` et attend sa sortie. Ces appels sont traités avant tout le
//! reste (ni instance unique, ni journal, ni boucle) et rendent la main aussitôt.

/// Étape signalée par l'installateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hook {
    Install,
    Updated,
    Obsolete,
    Uninstall,
}

impl Hook {
    /// Étape désignée par les arguments (sans le nom du programme) : premier argument, suivi
    /// d'une version.
    #[must_use]
    pub fn parse(args: &[String]) -> Option<Self> {
        let [step, _version, ..] = args else {
            return None;
        };
        match step.to_ascii_lowercase().as_str() {
            "--veloapp-install" => Some(Self::Install),
            "--veloapp-updated" => Some(Self::Updated),
            "--veloapp-obsolete" => Some(Self::Obsolete),
            "--veloapp-uninstall" => Some(Self::Uninstall),
            _ => None,
        }
    }
}

/// Réponse imposée à la question des données (installation silencieuse, CI) :
/// `APPLINKER_UNINSTALL_DATA=keep|remove`.
#[must_use]
pub fn data_choice(value: Option<&str>) -> Option<bool> {
    match value?.trim().to_ascii_lowercase().as_str() {
        "remove" => Some(true),
        "keep" => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
pub use windows::handle;

#[cfg(windows)]
mod windows {
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use applinker_ipc::Request;
    use applinker_platform as platform;

    use super::{Hook, data_choice};

    /// La question se ferme d'elle-même : sans réponse, les données sont conservées.
    const QUESTION_TIMEOUT: Duration = Duration::from_secs(60);
    /// Attente de la sortie du résident et de la fenêtre après leur demande d'arrêt.
    const RESIDENT_EXIT_TIMEOUT: Duration = Duration::from_secs(5);

    pub fn handle(hook: Hook) {
        // Mise à jour : l'entrée de démarrage vise `current\applinker.exe`, chemin stable ;
        // le résident la vérifie de toute façon à chaque démarrage.
        if hook == Hook::Uninstall {
            uninstall();
        }
    }

    fn uninstall() {
        stop_resident();
        close_interface();
        let _ = platform::remove_autostart();
        let Some(data) =
            applinker_config::default_dir().and_then(|c| c.parent().map(Path::to_path_buf))
        else {
            return;
        };
        let env = std::env::var("APPLINKER_UNINSTALL_DATA").ok();
        let remove = data_choice(env.as_deref()).unwrap_or_else(ask_to_remove_data);
        if remove && data.ends_with("AppLinker") {
            let _ = std::fs::remove_dir_all(&data);
        }
    }

    /// Demande l'arrêt au résident (les apps gérées restent ouvertes) et attend sa sortie.
    fn stop_resident() {
        let Ok(mut pipe) = platform::connect_resident() else {
            return; // il ne tourne pas
        };
        let _ = applinker_ipc::exchange(&mut pipe, &Request::Quit);
        drop(pipe);
        let start = Instant::now();
        while start.elapsed() < RESIDENT_EXIT_TIMEOUT {
            if matches!(platform::SingleInstance::acquire(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Ferme la fenêtre de cette installation (comme le bouton ×) : elle tient son journal ouvert.
    fn close_interface() {
        let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(Path::to_path_buf))
        else {
            return;
        };
        let ours = || {
            platform::snapshot(|name| name.eq_ignore_ascii_case("applinker-ui.exe"))
                .unwrap_or_default()
                .into_iter()
                .filter(|p| Path::new(&p.image).parent() == Some(dir.as_path()))
                .collect::<Vec<_>>()
        };
        for process in ours() {
            let _ = platform::request_close(&process);
        }
        let start = Instant::now();
        while !ours().is_empty() && start.elapsed() < RESIDENT_EXIT_TIMEOUT {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn ask_to_remove_data() -> bool {
        let strings = crate::strings::select("system", platform::prefers_french());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(platform::confirm("App Linker", strings.uninstall_question));
        });
        rx.recv_timeout(QUESTION_TIMEOUT).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|&a| a.to_owned()).collect()
    }

    #[test]
    fn installer_steps_are_recognised() {
        assert_eq!(
            Hook::parse(&args(&["--veloapp-install", "0.5.0"])),
            Some(Hook::Install)
        );
        assert_eq!(
            Hook::parse(&args(&["--veloapp-updated", "0.5.1"])),
            Some(Hook::Updated)
        );
        assert_eq!(
            Hook::parse(&args(&["--VeloApp-Obsolete", "0.5.0"])),
            Some(Hook::Obsolete)
        );
        assert_eq!(
            Hook::parse(&args(&["--veloapp-uninstall", "0.5.1"])),
            Some(Hook::Uninstall)
        );
    }

    #[test]
    fn ordinary_starts_are_not_steps() {
        assert_eq!(Hook::parse(&args(&[])), None);
        assert_eq!(Hook::parse(&args(&["--background"])), None);
        assert_eq!(
            Hook::parse(&args(&["--veloapp-install"])),
            None,
            "version manquante"
        );
        assert_eq!(Hook::parse(&args(&["0.5.0", "--veloapp-install"])), None);
    }

    #[test]
    fn data_choice_is_explicit_only() {
        assert_eq!(data_choice(Some("remove")), Some(true));
        assert_eq!(data_choice(Some(" KEEP ")), Some(false));
        assert_eq!(data_choice(Some("oui")), None);
        assert_eq!(data_choice(None), None);
    }
}
