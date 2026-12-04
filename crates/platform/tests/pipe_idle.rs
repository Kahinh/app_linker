//! Pipe de l'IPC sur un vrai Windows : un client connecté qui n'envoie rien ne garde pas
//! l'unique connexion ; l'interface suivante est servie après le délai d'inactivité (#141).
#![cfg(windows)]

use std::io::{Read, Write};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use applinker_platform::shell::{Flow, ShellEvent, ShellHandler, System, TrayState, TrayView};

/// Attente du second client et réponse reçue.
type Served = Option<(Duration, Vec<u8>)>;

#[derive(Default)]
struct Script {
    client: Option<JoinHandle<Served>>,
}

/// Un client muet occupe la connexion ; un second insiste jusqu'à être servi.
fn clients() -> Served {
    let _silent = applinker_platform::connect_resident().ok()?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if let Ok(mut pipe) = applinker_platform::connect_resident() {
            let mut reply = [0u8; 16];
            let read = pipe.write_all(b"ping").and_then(|()| pipe.read(&mut reply));
            return Some((start.elapsed(), reply[..read.unwrap_or(0)].to_vec()));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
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

    fn on_event(&mut self, event: ShellEvent, _: &mut dyn System) -> Flow {
        if matches!(event, ShellEvent::Reconcile { startup: true }) {
            self.client = Some(std::thread::spawn(clients));
        }
        Flow::Continue
    }

    fn on_request(&mut self, request: &[u8], _: &mut dyn System) -> (Vec<u8>, Flow) {
        ([b"re:", request].concat(), Flow::Exit)
    }
}

#[test]
fn a_silent_client_does_not_hold_the_pipe() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(40));
        eprintln!("client muet jamais déconnecté : pipe bloqué");
        std::process::exit(1);
    });
    let mut script = Script::default();
    assert!(applinker_platform::run(&mut script).is_ok());
    let served = script.client.take().and_then(|c| c.join().ok().flatten());
    let Some((waited, reply)) = served else {
        panic!("second client jamais servi");
    };
    assert_eq!(reply, b"re:ping");
    assert!(
        waited >= Duration::from_secs(4),
        "servi après le délai : {waited:?}"
    );
}
