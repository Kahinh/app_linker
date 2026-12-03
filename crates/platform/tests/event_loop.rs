//! Boucle du résident sur un vrai Windows : instantané, lancement suivi, arrêt forcé
//! d'un processus sans fenêtre, fin détectée par attente noyau, échéance ponctuelle.
#![cfg(windows)]

use std::collections::HashSet;
use std::time::Duration;

use applinker_core::LaunchTarget;
use applinker_core::engine::ProcessInfo;
use applinker_platform::shell::{Flow, ShellEvent, ShellHandler, System, TrayState, TrayView};

#[derive(Default)]
struct Script {
    launched: Option<ProcessInfo>,
    steps: Vec<&'static str>,
}

impl ShellHandler for Script {
    fn view(&self) -> TrayView {
        TrayView {
            state: TrayState::Active,
            tooltip: "test".into(),
            open_label: "o".into(),
            toggle_label: "t".into(),
            quit_label: "q".into(),
            folders: Vec::new(),
            open_folder_label: "o".into(),
            close_folder_label: "c".into(),
            enabled_label: "e".into(),
        }
    }

    fn on_event(&mut self, event: ShellEvent, sys: &mut dyn System) -> Flow {
        match event {
            ShellEvent::Reconcile { startup: true } => {
                sys.set_watched_names(HashSet::from(["cmd.exe".to_owned()]));
                let _ = sys.snapshot();
                let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
                let target = LaunchTarget::Exe {
                    exe: format!(r"{root}\System32\cmd.exe"),
                    args: ["/c", "ping", "-n", "30", "127.0.0.1"]
                        .map(String::from)
                        .to_vec(),
                    working_dir: None,
                };
                let info = sys.launch(&target, true).ok().flatten();
                assert!(info.is_some(), "cmd.exe lancé");
                if let Some(info) = &info {
                    // Sans fenêtre et avec arrêt forcé autorisé : arrêt immédiat.
                    sys.close(info, Some(500));
                }
                self.launched = info;
                self.steps.push("launched");
            }
            ShellEvent::ProcessExited(key) => {
                assert_eq!(Some(key), self.launched.as_ref().map(|i| i.key));
                self.steps.push("exited");
                sys.set_deadline(Some(sys.now() + 50));
            }
            ShellEvent::Deadline => {
                self.steps.push("deadline");
                return Flow::Exit;
            }
            _ => {}
        }
        Flow::Continue
    }
}

#[test]
fn launch_track_force_close_and_deadline() {
    // Garde-fou : une boucle bloquée ne doit pas figer la CI.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(60));
        eprintln!("boucle de messages bloquée");
        std::process::exit(1);
    });
    let mut script = Script::default();
    assert!(applinker_platform::run(&mut script).is_ok());
    assert_eq!(script.steps, ["launched", "exited", "deadline"]);
}
