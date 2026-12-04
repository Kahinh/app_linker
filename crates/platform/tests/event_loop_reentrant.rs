//! Boucle du résident sur un vrai Windows : une fin de processus signalée pendant qu'un
//! traitement pompe lui-même les messages (comme `ShellExecuteExW` pour une URI) n'est pas
//! perdue ; elle est traitée juste après (#138).
#![cfg(windows)]

use std::collections::HashSet;
use std::time::{Duration, Instant};

use applinker_core::LaunchTarget;
use applinker_core::engine::ProcessInfo;
use applinker_platform::shell::{Flow, ShellEvent, ShellHandler, System, TrayState, TrayView};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};

#[derive(Default)]
struct Script {
    launched: Option<ProcessInfo>,
    steps: Vec<&'static str>,
}

/// Boucle imbriquée de quelques secondes, le temps que le processus lancé se termine.
fn nested_pump(duration: Duration) {
    let start = Instant::now();
    let mut msg = MSG::default();
    while start.elapsed() < duration {
        // SAFETY: tampon valide ; messages de toutes les fenêtres du thread, comme le shell.
        while unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            // SAFETY: message reçu de PeekMessageW.
            unsafe { DispatchMessageW(&raw const msg) };
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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
                sys.set_watched_names(HashSet::from(["cmd.exe".to_owned()]));
                let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
                let target = LaunchTarget::Exe {
                    exe: format!(r"{root}\System32\cmd.exe"),
                    args: ["/c", "exit"].map(String::from).to_vec(),
                    working_dir: None,
                };
                self.launched = sys.launch(&target, true).ok().flatten();
                assert!(self.launched.is_some(), "cmd.exe lancé");
                // La fin de cmd.exe est signalée pendant cette boucle imbriquée.
                nested_pump(Duration::from_secs(3));
                self.steps.push("pumped");
            }
            ShellEvent::ProcessExited(key) => {
                assert_eq!(Some(key), self.launched.as_ref().map(|i| i.key));
                self.steps.push("exited");
                return Flow::Exit;
            }
            _ => {}
        }
        Flow::Continue
    }

    fn on_request(&mut self, _: &[u8], _: &mut dyn System) -> (Vec<u8>, Flow) {
        (Vec::new(), Flow::Continue)
    }
}

#[test]
fn an_exit_signaled_during_a_nested_message_loop_is_not_lost() {
    // Sans correction, la fin est perdue et la boucle ne s'arrête jamais : échec franc.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(30));
        eprintln!("fin de processus perdue : boucle de messages bloquée");
        std::process::exit(1);
    });
    let mut script = Script::default();
    assert!(applinker_platform::run(&mut script).is_ok());
    assert_eq!(script.steps, ["pumped", "exited"]);
}
