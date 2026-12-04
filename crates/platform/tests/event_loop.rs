//! Boucle du résident sur un vrai Windows : instantané, lancement suivi, arrêt forcé
//! d'un processus sans fenêtre, fin détectée par attente noyau, échéance ponctuelle, et deux
//! demandes de l'interface sur le pipe de l'IPC.
#![cfg(windows)]

use std::collections::HashSet;
use std::io::{Read, Write};
use std::thread::JoinHandle;
use std::time::Duration;

use applinker_core::LaunchTarget;
use applinker_core::engine::ProcessInfo;
use applinker_platform::shell::{Flow, ShellEvent, ShellHandler, System, TrayState, TrayView};

#[derive(Default)]
struct Script {
    launched: Option<ProcessInfo>,
    steps: Vec<&'static str>,
    requests: Vec<Vec<u8>>,
    client: Option<JoinHandle<Vec<Vec<u8>>>>,
}

/// L'interface : deux demandes sur une même connexion, chacune suivie de sa réponse.
fn client() -> Vec<Vec<u8>> {
    let mut replies = Vec::new();
    let Ok(mut pipe) = applinker_platform::connect_resident() else {
        return replies;
    };
    for request in [&b"un"[..], b"deux"] {
        let mut reply = [0u8; 64];
        let read = pipe.write_all(request).and_then(|()| pipe.read(&mut reply));
        replies.push(reply[..read.unwrap_or(0)].to_vec());
    }
    replies
}

impl ShellHandler for Script {
    fn view(&self) -> TrayView {
        TrayView {
            state: TrayState::Active,
            tooltip: "test".into(),
            open_label: "o".into(),
            toggle_label: "t".into(),
            quit_label: "q".into(),
            actions: Vec::new(),
            toggles_label: "d".into(),
            toggles: Vec::new(),
            profiles_label: String::new(),
            profiles: Vec::new(),
        }
    }

    fn on_event(&mut self, event: ShellEvent, sys: &mut dyn System) -> Flow {
        match event {
            ShellEvent::Reconcile { startup: true } => {
                self.client = Some(std::thread::spawn(client));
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
            ShellEvent::Deadline if self.requests.len() < 2 => {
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

    fn on_request(&mut self, request: &[u8], _: &mut dyn System) -> (Vec<u8>, Flow) {
        self.requests.push(request.to_vec());
        ([b"re:", request].concat(), Flow::Continue)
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
    assert_eq!(script.requests, [b"un".to_vec(), b"deux".to_vec()]);
    let replies = script.client.take().map(|c| c.join().unwrap_or_default());
    assert_eq!(replies, Some(vec![b"re:un".to_vec(), b"re:deux".to_vec()]));
}
