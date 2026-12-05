//! Bout en bout sur un vrai Windows (runner CI) : vraie boucle, vraie surveillance, vrai moteur,
//! vrai contrôleur. L'utilisateur ouvre la principale d'un dossier en mode Principal ; on observe
//! ce qu'App Linker lance, ferme ou laisse, par le journal d'activité lu comme l'interface (IPC).
//!
//! Les apps sont des copies, aux noms propres à chaque scénario, de `PING.EXE` (sans fenêtre) ou
//! de l'app factice `fakeapp` (#40 : refuse de fermer, plante, démarre lentement), pour ne jamais
//! confondre avec un processus déjà présent sur la machine.
//!
//! Hors d'atteinte ici : l'élévation (les runners sont administrateurs, UAC désactivé) ; le
//! lancement qui la demande est couvert par la correspondance d'erreur typée de `platform`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use applinker_core::engine::{ProcessInfo, ProcessKey};
use applinker_core::{App, AppId, Config, Folder, FolderId, LaunchTarget, Mode};
use applinker_ipc::{Activity, ActivityKind, Request, Response};
use applinker_platform::shell::{
    Flow, FolderAction, FolderOrder, ShellEvent, ShellHandler, System, TrayView,
};

use crate::resident::{FORCE_AFTER_MS, Host, Resident};
use crate::strings::FR;

/// Une seule boucle de messages à la fois dans le processus de test (icône, pipe, horloge).
static LOOP: Mutex<()> = Mutex::new(());
/// Au-delà, le scénario est bloqué : le test échoue au lieu de pendre la CI.
const SCENARIO_TIMEOUT: Duration = Duration::from_secs(60);

struct NoUi;
impl Host for NoUi {
    fn open(&mut self) {}
    fn set_folder_enabled(&mut self, _: &FolderId, _: bool) -> Result<Config, String> {
        Err("sans objet".into())
    }
    fn switch_profile(&mut self, _: &applinker_core::ProfileId) -> Result<Config, String> {
        Err("sans objet".into())
    }
    fn reload(&mut self) -> Result<Config, String> {
        Err("sans objet".into())
    }
    fn save_launched(&mut self, _: &str) {}
    fn check_update(&mut self) {}
}

/// Répertoire des copies d'exécutables d'un scénario.
fn scratch(scenario: &str) -> PathBuf {
    std::env::temp_dir().join(format!("applinker-e2e-{}-{scenario}", std::process::id()))
}

fn copy_as(source: &Path, scenario: &str, name: &str) -> String {
    let dir = scratch(scenario);
    let exe = dir.join(name);
    let copied = std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(source, &exe));
    assert!(copied.is_ok(), "copie de {} : {copied:?}", source.display());
    exe.to_string_lossy().into_owned()
}

fn exe(exe: String, args: &[&str]) -> LaunchTarget {
    LaunchTarget::Exe {
        exe,
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        working_dir: None,
    }
}

/// Copie de `PING.EXE` : processus sans fenêtre qui dure `count` secondes environ.
fn pinger(scenario: &str, name: &str, count: &str) -> LaunchTarget {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let ping = PathBuf::from(format!(r"{root}\System32\PING.EXE"));
    exe(copy_as(&ping, scenario, name), &["-n", count, "127.0.0.1"])
}

/// Copie de l'app factice, construite par `cargo test --workspace` dans `<cible>/<profil>/examples`
/// (l'exécutable de test est rangé plus bas, dans `deps` ou `build/…/out` selon la version de cargo).
fn fakeapp(scenario: &str, name: &str, args: &[&str]) -> LaunchTarget {
    let test = std::env::current_exe().unwrap_or_default();
    let built = test
        .ancestors()
        .map(|dir| dir.join(r"examples\fakeapp.exe"))
        .find(|exe| exe.exists());
    assert!(
        built.is_some(),
        "fakeapp.exe introuvable au-dessus de {} : lancer `cargo test --workspace`",
        test.display()
    );
    let built = built.unwrap_or_default();
    exe(copy_as(&built, scenario, name), args)
}

/// Dossier en mode Principal : `main` lance `linked`, et sa fin ferme ce qu'App Linker a lancé.
fn folder_of(main: App, linked: App) -> Config {
    Config {
        apps: vec![main, linked],
        folders: vec![Folder {
            id: FolderId("f".into()),
            name: "Test".into(),
            mode: Mode::Main,
            main_app: Some(AppId("main".into())),
            items: vec![AppId("main".into()), AppId("linked".into())],
            enabled: true,
            auto_launch: true,
            close_policy: None,
            close_scope: None,
            close_delay_ms: Some(200),
            links: Vec::new(),
            links_window: applinker_core::model::LinksWindow::Dedicated,
            cascade: false,
            conditions: None,
            hotkey: None,
            placements: Vec::new(),
            foreground: None,
        }],
        ..Config::default()
    }
}

/// Ce que l'utilisateur a vu pendant le scénario.
#[derive(Default)]
struct Seen {
    main: Option<ProcessKey>,
    exited: Vec<ProcessKey>,
    activity: Vec<Activity>,
    /// Processus surveillés encore présents à la fin (après `Scenario::linger`).
    survivors: Vec<ProcessInfo>,
    elapsed: Duration,
    /// Actions du menu de l'icône après le dernier événement.
    menu: Vec<String>,
    /// Le dossier a été fermé depuis le menu.
    closed_from_menu: bool,
}

impl Seen {
    fn main_exited(&self) -> bool {
        self.main.is_some_and(|m| self.exited.contains(&m))
    }

    fn count(&self, what: ActivityKind, app: &str) -> usize {
        self.activity
            .iter()
            .filter(|a| a.what == what && a.app.as_deref() == Some(app))
            .count()
    }

    fn survives(&self, image: &str) -> bool {
        self.survivors.iter().any(|p| p.image.ends_with(image))
    }
}

struct Scenario {
    name: &'static str,
    config: Config,
    /// Fin du scénario, du point de vue de l'utilisateur.
    done: fn(&Seen) -> bool,
    /// Attente après la fin, avant de relever les processus restants.
    linger: Duration,
    /// L'utilisateur passe par le menu de l'icône (#129) au lieu d'ouvrir la principale.
    by_menu: bool,
}

impl Scenario {
    fn run(self) -> Seen {
        let _one_loop = LOOP
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (alive, watchdog) = mpsc::channel::<()>();
        let name = self.name;
        std::thread::spawn(move || {
            if watchdog.recv_timeout(SCENARIO_TIMEOUT) == Err(mpsc::RecvTimeoutError::Timeout) {
                eprintln!("scénario « {name} » bloqué");
                std::process::exit(1);
            }
        });
        let main_target = self.config.apps[0].launch.clone();
        let mut user = User {
            resident: Resident::new(&FR, self.config, false, NoUi),
            main_target,
            done: self.done,
            linger: self.linger,
            by_menu: self.by_menu,
            seen: Seen::default(),
        };
        let started = Instant::now();
        assert!(
            applinker_platform::run(&mut user).is_ok(),
            "boucle de messages"
        );
        user.seen.elapsed = started.elapsed();
        drop(alive);
        kill_leftovers(self.name);
        user.seen
    }
}

/// Termine ce qu'un scénario laisse ouvert exprès, puis efface ses copies.
fn kill_leftovers(scenario: &str) {
    let dir = scratch(scenario);
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/IM"])
            .arg(entry.file_name())
            .output();
    }
    std::thread::sleep(Duration::from_millis(300));
    let _ = std::fs::remove_dir_all(dir);
}

/// Joue le rôle de l'utilisateur autour du vrai résident.
struct User {
    resident: Resident<NoUi>,
    main_target: LaunchTarget,
    done: fn(&Seen) -> bool,
    linger: Duration,
    by_menu: bool,
    seen: Seen,
}

impl User {
    /// Le journal, tel que l'interface le lit.
    fn activity(&mut self, sys: &mut dyn System) -> Vec<Activity> {
        let request = applinker_ipc::encode(&Request::Activity).unwrap_or_default();
        let (reply, _) = self.resident.on_request(&request, sys);
        match applinker_ipc::decode(&reply) {
            Ok(Response::Activity { entries }) => entries,
            other => panic!("réponse inattendue : {other:?}"),
        }
    }

    /// L'utilisateur ouvre la principale.
    fn open_main(&mut self, sys: &mut dyn System) {
        let started = sys.launch(&self.main_target, false).ok().flatten();
        assert!(started.is_some(), "principale lancée");
        self.seen.main = started.as_ref().map(|i| i.key);
        if let Some(info) = started {
            self.resident
                .on_event(ShellEvent::ProcessStarted(info), sys);
        }
    }
}

/// Tout s'ouvre pendant le traitement du démarrage, et plus rien n'arrive ensuite : comme
/// l'utilisateur qui revient au menu une fois les fenêtres affichées, on réveille la boucle par
/// des demandes d'état sur le pipe, jusqu'à la fin de la boucle.
fn look_at_the_menu_later() {
    // Le temps que les fenêtres s'affichent : sans fenêtre, une fermeture polie est impossible.
    std::thread::sleep(Duration::from_millis(1500));
    let mut answered = false;
    for _ in 0..40 {
        let asked = applinker_platform::connect_resident()
            .map_err(|e| e.to_string())
            .and_then(|mut pipe| {
                applinker_ipc::exchange(&mut pipe, &Request::State).map_err(|e| e.to_string())
            });
        match asked {
            Ok(_) => answered = true,
            // Boucle terminée : plus personne ne répond.
            Err(_) if answered => return,
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

impl User {
    /// Ouvre le dossier depuis le menu au démarrage, puis le ferme dès que le menu le montre
    /// entièrement ouvert.
    fn use_menu(&mut self, startup: bool, sys: &mut dyn System) {
        let view = self.resident.view();
        self.seen.menu = view.actions.iter().map(|a| a.menu_text()).collect();
        let fully_open = matches!(
            &view.actions[..],
            [only] if only.action == FolderAction::Close && only.enabled
        );
        let order = if startup {
            FolderOrder::Open
        } else if fully_open && !self.seen.closed_from_menu {
            self.seen.closed_from_menu = true;
            FolderOrder::Close
        } else {
            return;
        };
        self.resident.on_event(
            ShellEvent::Folder {
                folder: FolderId("f".into()),
                order,
            },
            sys,
        );
        self.seen.menu = self
            .resident
            .view()
            .actions
            .iter()
            .map(|a| a.menu_text())
            .collect();
    }
}

impl ShellHandler for User {
    fn view(&self) -> TrayView {
        self.resident.view()
    }

    fn on_request(&mut self, request: &[u8], sys: &mut dyn System) -> (Vec<u8>, Flow) {
        let reply = self.resident.on_request(request, sys);
        if self.by_menu {
            self.use_menu(false, sys);
        }
        reply
    }

    fn on_event(&mut self, event: ShellEvent, sys: &mut dyn System) -> Flow {
        let startup = matches!(event, ShellEvent::Reconcile { startup: true });
        if let ShellEvent::ProcessExited(key) = &event {
            self.seen.exited.push(*key);
        }
        let flow = self.resident.on_event(event, sys);
        if startup && !self.by_menu {
            self.open_main(sys);
        } else if self.by_menu {
            if startup {
                std::thread::spawn(look_at_the_menu_later);
            }
            self.use_menu(startup, sys);
        }
        self.seen.activity = self.activity(sys);
        if !(self.done)(&self.seen) {
            return flow;
        }
        std::thread::sleep(self.linger);
        self.seen.survivors = sys.snapshot();
        Flow::Exit
    }
}

fn names(seen: &Seen) -> Vec<String> {
    seen.activity
        .iter()
        .map(|a| format!("{:?} {}", a.what, a.name))
        .collect()
}

#[test]
fn main_app_drives_linked_app_end_to_end() {
    let main = App::new(
        "main",
        "Principale",
        pinger("drive", "al-drive-main.exe", "3"),
    );
    let mut linked = App::new(
        "linked",
        "Liée",
        pinger("drive", "al-drive-linked.exe", "60"),
    );
    linked.force_kill = true; // sans fenêtre : seule la fermeture forcée est possible
    let seen = Scenario {
        name: "drive",
        config: folder_of(main, linked),
        done: |seen| seen.exited.len() >= 2,
        linger: Duration::ZERO,
        by_menu: false,
    }
    .run();
    assert_eq!(
        seen.exited.first(),
        seen.main.as_ref(),
        "la principale s'arrête d'abord"
    );
    assert_eq!(seen.count(ActivityKind::Launched, "linked"), 1);
    assert_eq!(seen.count(ActivityKind::Closed, "linked"), 1);
}

#[test]
fn app_with_a_window_closes_cleanly() {
    let main = App::new(
        "main",
        "Principale",
        fakeapp("clean", "al-clean-main.exe", &["--exit-after", "2500"]),
    );
    let linked = App::new(
        "linked",
        "Liée",
        fakeapp("clean", "al-clean-linked.exe", &[]),
    );
    let seen = Scenario {
        name: "clean",
        config: folder_of(main, linked),
        done: |seen| seen.exited.len() >= 2,
        linger: Duration::ZERO,
        by_menu: false,
    }
    .run();
    assert_eq!(
        seen.count(ActivityKind::Closed, "linked"),
        1,
        "{:?}",
        names(&seen)
    );
    assert!(
        seen.elapsed < Duration::from_millis(u64::from(FORCE_AFTER_MS)),
        "fermée par WM_CLOSE, sans attendre l'arrêt forcé ({:?})",
        seen.elapsed
    );
}

#[test]
fn app_refusing_to_close_is_left_open_without_force_kill() {
    let main = App::new(
        "main",
        "Principale",
        fakeapp("refuse", "al-refuse-main.exe", &["--exit-after", "2500"]),
    );
    let linked = App::new(
        "linked",
        "Liée",
        fakeapp("refuse", "al-refuse-linked.exe", &["--refuse-close"]),
    );
    let seen = Scenario {
        name: "refuse",
        config: folder_of(main, linked),
        done: |seen| seen.count(ActivityKind::Closed, "linked") > 0,
        linger: Duration::from_secs(3),
        by_menu: false,
    }
    .run();
    assert!(
        seen.survives("al-refuse-linked.exe"),
        "l'app qui refuse reste ouverte : on ne force jamais sans l'accord de l'utilisateur"
    );
}

#[test]
fn app_refusing_to_close_is_stopped_with_force_kill() {
    let main = App::new(
        "main",
        "Principale",
        fakeapp("force", "al-force-main.exe", &["--exit-after", "2500"]),
    );
    let mut linked = App::new(
        "linked",
        "Liée",
        fakeapp("force", "al-force-linked.exe", &["--refuse-close"]),
    );
    linked.force_kill = true;
    let seen = Scenario {
        name: "force",
        config: folder_of(main, linked),
        done: |seen| seen.exited.len() >= 2,
        linger: Duration::ZERO,
        by_menu: false,
    }
    .run();
    assert!(
        seen.elapsed >= Duration::from_millis(u64::from(FORCE_AFTER_MS)),
        "WM_CLOSE d'abord, arrêt forcé seulement après le délai ({:?})",
        seen.elapsed
    );
}

#[test]
fn crashed_linked_app_is_neither_relaunched_nor_closed() {
    let main = App::new(
        "main",
        "Principale",
        fakeapp("crash", "al-crash-main.exe", &["--exit-after", "5000"]),
    );
    let linked = App::new(
        "linked",
        "Liée",
        fakeapp("crash", "al-crash-linked.exe", &["--crash-after", "1000"]),
    );
    let seen = Scenario {
        name: "crash",
        config: folder_of(main, linked),
        done: Seen::main_exited,
        linger: Duration::from_millis(500),
        by_menu: false,
    }
    .run();
    let log = names(&seen);
    assert_eq!(seen.exited.len(), 2, "plantage puis fin de la principale");
    assert_eq!(seen.count(ActivityKind::Launched, "linked"), 1, "{log:?}");
    assert_eq!(seen.count(ActivityKind::Closed, "linked"), 0, "{log:?}");
    assert!(seen.survivors.is_empty(), "rien ne reste ouvert");
}

#[test]
fn slow_starting_app_is_followed_and_closed() {
    let main = App::new(
        "main",
        "Principale",
        fakeapp("slow", "al-slow-main.exe", &["--exit-after", "4500"]),
    );
    let linked = App::new(
        "linked",
        "Liée",
        fakeapp("slow", "al-slow-linked.exe", &["--start-delay", "2500"]),
    );
    let seen = Scenario {
        name: "slow",
        config: folder_of(main, linked),
        done: |seen| seen.exited.len() >= 2,
        linger: Duration::ZERO,
        by_menu: false,
    }
    .run();
    assert_eq!(
        seen.count(ActivityKind::Closed, "linked"),
        1,
        "{:?}",
        names(&seen)
    );
}

#[test]
fn missing_linked_app_is_reported_and_the_folder_goes_on() {
    let main = App::new(
        "main",
        "Principale",
        // Assez longtemps pour les trois tentatives (2 s puis 4 s d'écart).
        fakeapp("missing", "al-missing-main.exe", &["--exit-after", "9000"]),
    );
    let gone = scratch("missing").join("supprimee.exe");
    let linked = App::new(
        "linked",
        "Liée",
        exe(gone.to_string_lossy().into_owned(), &[]),
    );
    let seen = Scenario {
        name: "missing",
        config: folder_of(main, linked),
        done: Seen::main_exited,
        linger: Duration::ZERO,
        by_menu: false,
    }
    .run();
    let log = names(&seen);
    assert_eq!(
        seen.count(ActivityKind::LaunchFailed, "linked"),
        1,
        "un seul échec signalé, après les tentatives plafonnées : {log:?}"
    );
    assert_eq!(seen.count(ActivityKind::Launched, "linked"), 0, "{log:?}");
}

#[test]
fn folder_is_opened_then_closed_from_the_tray_menu() {
    let main = App::new(
        "main",
        "Principale",
        fakeapp("menu", "al-menu-main.exe", &[]),
    );
    let linked = App::new("linked", "Liée", fakeapp("menu", "al-menu-linked.exe", &[]));
    let seen = Scenario {
        name: "menu",
        config: folder_of(main, linked),
        done: |seen| seen.exited.len() >= 2,
        linger: Duration::ZERO,
        by_menu: true,
    }
    .run();
    let log = names(&seen);
    assert!(
        seen.closed_from_menu,
        "le menu a montré le dossier ouvert : {log:?}"
    );
    for app in ["main", "linked"] {
        assert_eq!(
            seen.count(ActivityKind::Launched, app),
            1,
            "{app} : {log:?}"
        );
        assert_eq!(seen.count(ActivityKind::Closed, app), 1, "{app} : {log:?}");
    }
    assert_eq!(seen.menu, ["Ouvrir Test"], "le menu suit l'état observé");
}
