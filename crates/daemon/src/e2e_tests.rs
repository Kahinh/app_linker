//! Bout en bout sur un vrai Windows (runner CI) : vraie boucle, vraie surveillance, vrai moteur,
//! vrai contrôleur. Une principale démarre, l'app liée est lancée ; la principale se termine,
//! l'app liée est fermée. Les deux sont des copies de `PING.EXE` aux noms uniques, pour ne
//! jamais confondre avec un processus déjà présent sur la machine.

use std::time::Duration;

use applinker_core::engine::{ProcessInfo, ProcessKey};
use applinker_core::{App, AppId, Config, Folder, FolderId, LaunchTarget, Mode};
use applinker_platform::shell::{Flow, ShellEvent, ShellHandler, System, TrayView};

use crate::resident::{Host, Resident};
use crate::strings::FR;

struct NoUi;
impl Host for NoUi {
    fn open(&mut self) {}
    fn set_folder_enabled(&mut self, _: &FolderId, _: bool) -> Result<Config, String> {
        Err("sans objet".into())
    }
    fn reload(&mut self) -> Result<Config, String> {
        Err("sans objet".into())
    }
}

fn system32(exe: &str) -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{root}\System32\{exe}")
}

/// Copie `PING.EXE` sous un nom propre au test et renvoie la cible de lancement.
fn pinger(name: &str, count: &str) -> LaunchTarget {
    let dir = std::env::temp_dir().join(format!("applinker-e2e-{}", std::process::id()));
    let exe = dir.join(name);
    let copied =
        std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(system32("PING.EXE"), &exe));
    assert!(copied.is_ok(), "copie de PING.EXE : {copied:?}");
    LaunchTarget::Exe {
        exe: exe.to_string_lossy().into_owned(),
        args: ["-n", count, "127.0.0.1"].map(String::from).to_vec(),
        working_dir: None,
    }
}

fn config() -> Config {
    let main = App::new("main", "Principale", pinger("al-e2e-main.exe", "3"));
    let mut linked = App::new("linked", "Liée", pinger("al-e2e-linked.exe", "60"));
    linked.force_kill = true; // sans fenêtre : seule la fermeture forcée est possible
    Config {
        apps: vec![main, linked],
        folders: vec![Folder {
            id: FolderId("f".into()),
            name: "Test".into(),
            mode: Mode::Main,
            main_app: Some(AppId("main".into())),
            items: vec![AppId("main".into()), AppId("linked".into())],
            enabled: true,
            close_policy: None,
            close_scope: None,
            close_delay_ms: Some(200),
        }],
        ..Config::default()
    }
}

/// Joue le rôle de l'utilisateur autour du vrai résident.
struct User {
    resident: Resident<NoUi>,
    main_target: LaunchTarget,
    main: Option<ProcessKey>,
    exited: Vec<ProcessKey>,
}

impl ShellHandler for User {
    fn view(&self) -> TrayView {
        self.resident.view()
    }

    fn on_request(&mut self, request: &[u8], sys: &mut dyn System) -> (Vec<u8>, Flow) {
        self.resident.on_request(request, sys)
    }

    fn on_event(&mut self, event: ShellEvent, sys: &mut dyn System) -> Flow {
        let startup = matches!(event, ShellEvent::Reconcile { startup: true });
        if let ShellEvent::ProcessExited(key) = &event {
            self.exited.push(*key);
        }
        let flow = self.resident.on_event(event, sys);
        if startup {
            // L'utilisateur ouvre la principale (elle se termine seule au bout de ~2 s).
            let main = self.main_target.clone();
            let started: Option<ProcessInfo> = sys.launch(&main, true).ok().flatten();
            assert!(started.is_some(), "principale lancée");
            self.main = started.as_ref().map(|i| i.key);
            if let Some(info) = started {
                self.resident
                    .on_event(ShellEvent::ProcessStarted(info), sys);
            }
        }
        // Principale puis app liée terminées : le scénario est complet.
        if self.exited.len() >= 2 {
            Flow::Exit
        } else {
            flow
        }
    }
}

#[test]
fn main_app_drives_linked_app_end_to_end() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(60));
        eprintln!("scénario bloqué");
        std::process::exit(1);
    });
    let config = config();
    let main_target = config.apps[0].launch.clone();
    let resident = Resident::new(&FR, config, false, NoUi);
    let mut user = User {
        resident,
        main_target,
        main: None,
        exited: Vec::new(),
    };
    assert!(applinker_platform::run(&mut user).is_ok());
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("applinker-e2e-{}", std::process::id())),
    );
    assert_eq!(
        user.exited.first(),
        user.main.as_ref(),
        "la principale s'arrête d'abord"
    );
    assert_eq!(
        user.exited.len(),
        2,
        "puis l'app liée, fermée par App Linker"
    );
}
