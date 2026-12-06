//! Le résident avec un système simulé : enchaînement moteur → contrôleur → moteur.

use std::collections::HashSet;

use applinker_core::engine::{Millis, ProcessInfo, ProcessKey};
use applinker_core::placement::{Placement, PlacementTarget, WindowState, Zone};
use applinker_core::trigger::{Conditions, Environment, Hotkey, Hours};
use applinker_core::{
    App, AppId, Config, Folder, FolderId, LaunchTarget, Link, LinkId, LinksWindow, Mode,
};
use applinker_core::{Profile, ProfileId};
use applinker_platform::links::{Outcome, Request};
use applinker_platform::placement::Request as PlaceRequest;
use applinker_platform::shell::{
    CloseOutcome, Flow, FolderOrder, ShellEvent, ShellHandler, System, TrayState,
};

use super::{FORCE_AFTER_MS, Host, Resident, SAFETY_NET_MS, SHELL_CHECK_BEFORE_GRACE_END_MS};
use crate::strings::FR;

const DOFUS: &str = r"C:\Games\Dofus.exe";
const MAP: &str = r"C:\Tools\Map.exe";

/// Poste simulé : compte les ouvertures ; la configuration « sur disque » est `disk`.
#[derive(Default)]
struct Count {
    opened: u32,
    disk: Option<Config>,
    /// Dernière mémoire des apps lancées enregistrée.
    launched: Option<String>,
    update_checks: u32,
}
impl Host for Count {
    fn open(&mut self) {
        self.opened += 1;
    }
    fn set_folder_enabled(&mut self, folder: &FolderId, enabled: bool) -> Result<Config, String> {
        let disk = self.disk.as_mut().ok_or("lecture seule")?;
        let target = disk
            .folders
            .iter_mut()
            .find(|f| &f.id == folder)
            .ok_or("absent")?;
        target.enabled = enabled;
        Ok(disk.clone())
    }
    fn switch_profile(&mut self, profile: &ProfileId) -> Result<Config, String> {
        let disk = self.disk.as_mut().ok_or("lecture seule")?;
        if !disk.switch_profile(profile) {
            return Err("absent".into());
        }
        Ok(disk.clone())
    }
    fn reload(&mut self) -> Result<Config, String> {
        self.disk.clone().ok_or_else(|| "illisible".into())
    }
    fn save_launched(&mut self, text: &str) {
        self.launched = Some(text.to_owned());
    }
    fn check_update(&mut self) {
        self.update_checks += 1;
    }
}

/// Un placement demandé : noms et zone de chaque fenêtre, puis l'app au premier plan.
type Arranged = (Vec<(Vec<String>, Zone)>, Option<Vec<String>>);

/// Système simulé : enregistre les appels ; les lancements réussissent sauf `fail`.
#[derive(Default)]
struct Fake {
    now: Millis,
    next_pid: u32,
    fail: bool,
    running: Vec<ProcessInfo>,
    launched: Vec<String>,
    closed: Vec<(ProcessKey, Option<u32>)>,
    names: HashSet<String>,
    deadline: Option<Millis>,
    notified: Vec<(String, String)>,
    forced_closes_cancelled: u32,
    snapshots: u32,
    /// Liens ouverts : (adresses, fenêtre réservée) ; `missing` simule un navigateur désinstallé.
    links: Vec<(Vec<String>, bool)>,
    missing: Vec<String>,
    /// Raccourcis inscrits ; ceux de `taken` sont refusés.
    hotkeys: Vec<Hotkey>,
    taken: Vec<Hotkey>,
    environment: Option<Environment>,
    environment_reads: std::cell::Cell<u32>,
    /// Placements demandés : (noms et zone par fenêtre, premier plan).
    arranged: Vec<Arranged>,
    /// Fenêtres de liens attendues (dossier, navigateurs) ; fermetures demandées par dossier.
    links_expected: Vec<(FolderId, Vec<String>)>,
    links_closed: Vec<FolderId>,
}

impl System for Fake {
    fn now(&self) -> Millis {
        self.now
    }
    fn launch(
        &mut self,
        target: &LaunchTarget,
        _minimized: bool,
    ) -> Result<Option<ProcessInfo>, String> {
        let LaunchTarget::Exe { exe, .. } = target else {
            return Ok(None);
        };
        self.launched.push(exe.clone());
        if self.fail {
            return Err("introuvable".into());
        }
        self.next_pid += 4;
        let info = ProcessInfo {
            key: ProcessKey {
                pid: self.next_pid,
                created: self.now,
            },
            image: exe.clone(),
        };
        self.running.push(info.clone());
        Ok(Some(info))
    }
    fn close(&mut self, process: &ProcessInfo, force_after_ms: Option<u32>) -> CloseOutcome {
        self.closed.push((process.key, force_after_ms));
        CloseOutcome::Requested
    }
    fn snapshot(&mut self) -> Vec<ProcessInfo> {
        self.snapshots += 1;
        self.running.clone()
    }
    fn set_watched_names(&mut self, names: HashSet<String>) {
        self.names = names;
    }
    fn set_deadline(&mut self, at: Option<Millis>) {
        self.deadline = at;
    }
    fn notify(&mut self, title: &str, body: &str) {
        self.notified.push((title.to_owned(), body.to_owned()));
    }
    fn cancel_forced_closes(&mut self) {
        self.forced_closes_cancelled += 1;
    }
    fn environment(&self) -> Environment {
        self.environment_reads.set(self.environment_reads.get() + 1);
        self.environment.unwrap_or(Environment {
            minute: 12 * 60,
            weekday: 1,
            on_ac_power: true,
            displays: 1,
        })
    }
    fn set_hotkeys(&mut self, hotkeys: &[Hotkey]) -> Vec<usize> {
        self.hotkeys = hotkeys.to_vec();
        (0..hotkeys.len())
            .filter(|&i| self.taken.contains(&hotkeys[i]))
            .collect()
    }
    fn open_links(&mut self, links: &[Request<'_>], dedicated: bool) -> Outcome {
        let urls = links.iter().map(|l| l.url.to_owned()).collect();
        self.links.push((urls, dedicated));
        Outcome {
            missing: self.missing.clone(),
            failure: None,
            browsers: vec![r"C:\Program Files\Mozilla Firefox\firefox.exe".into()],
        }
    }
    fn expect_links_window(&mut self, folder: &FolderId, browsers: &[String], _wait_ms: u32) {
        self.links_expected
            .push((folder.clone(), browsers.to_vec()));
    }
    fn close_links_window(&mut self, folder: &FolderId) -> usize {
        self.links_closed.push(folder.clone());
        // Comme en vrai : rien à fermer si aucune fenêtre n'était attendue (ou déjà fermée).
        usize::from(self.links_expected.iter().any(|(f, _)| f == folder))
    }
    fn arrange(&mut self, requests: &[PlaceRequest], front: Option<Vec<String>>) -> Vec<String> {
        let windows = requests
            .iter()
            .map(|r| (r.names.clone(), r.placement.zone))
            .collect();
        self.arranged.push((windows, front));
        Vec::new()
    }
}

fn app(id: &str, exe: &str) -> App {
    App::exe(id, exe)
}

fn config() -> Config {
    Config {
        apps: vec![
            app("dofus", DOFUS),
            app("map", MAP),
            app("unused", r"C:\Unused.exe"),
        ],
        folders: vec![Folder {
            id: FolderId("f".into()),
            name: "Dofus".into(),
            mode: Mode::Main,
            main_app: Some(AppId("dofus".into())),
            items: vec![AppId("dofus".into()), AppId("map".into())],
            enabled: true,
            auto_launch: true,
            close_policy: None,
            close_scope: None,
            close_delay_ms: None,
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

fn resident(config: Config) -> Resident<Count> {
    Resident::new(&FR, config, false, Count::default())
}

fn start(r: &mut Resident<Count>, sys: &mut Fake, image: &str) -> ProcessKey {
    sys.next_pid += 4;
    let info = ProcessInfo {
        key: ProcessKey {
            pid: sys.next_pid,
            created: sys.now,
        },
        image: image.into(),
    };
    sys.running.push(info.clone());
    r.on_event(ShellEvent::ProcessStarted(info.clone()), sys);
    info.key
}

fn deliver_deadline(r: &mut Resident<Count>, sys: &mut Fake) {
    if let Some(at) = sys.deadline {
        sys.now = sys.now.max(at);
        r.on_event(ShellEvent::Deadline, sys);
    }
}

#[test]
fn startup_watches_only_names_of_enabled_folders() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    let expected: HashSet<String> = ["dofus.exe", "map.exe"].map(String::from).into();
    assert_eq!(sys.names, expected);
    assert_eq!(
        sys.deadline, None,
        "aucune app sans fenêtre : aucun minuteur"
    );
}

#[test]
fn updates_are_looked_for_once_per_start_without_a_timer() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    // Reprise de veille, Explorateur relancé : pas de nouvelle recherche.
    r.on_event(ShellEvent::Reconcile { startup: false }, &mut sys);
    assert_eq!(r.host.update_checks, 1);
    assert_eq!(
        sys.deadline, None,
        "aucune échéance armée pour la mise à jour"
    );

    let mut off = config();
    off.settings.check_for_updates = false;
    let mut r = resident(off);
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert_eq!(r.host.update_checks, 0);
}

#[test]
fn main_app_launches_then_closes_linked_app() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    let dofus = start(&mut r, &mut sys, DOFUS);
    assert_eq!(sys.launched, [MAP]);
    assert_eq!(
        sys.deadline, None,
        "le processus lancé a été reconnu tout de suite"
    );
    r.on_event(ShellEvent::ProcessExited(dofus), &mut sys);
    assert_eq!(sys.deadline, Some(5_000));
    deliver_deadline(&mut r, &mut sys);
    let map = sys.running.iter().find(|p| p.image == MAP).map(|p| p.key);
    assert_eq!(
        sys.closed,
        vec![(
            map.unwrap_or(ProcessKey { pid: 0, created: 0 }),
            Some(FORCE_AFTER_MS)
        )],
        "ouverte par App Linker : arrêtée si elle ne se ferme pas (#182)"
    );
}

#[test]
fn the_dedicated_links_window_closes_with_the_folder() {
    let mut config = config();
    config.links = vec![Link {
        id: LinkId("map".into()),
        url: "https://dofus.example/map".into(),
        name: None,
        browser: None,
    }];
    config.folders[0].links = vec![LinkId("map".into())];
    let mut r = resident(config);
    let mut sys = Fake::default();
    let dofus = start(&mut r, &mut sys, DOFUS);
    let folder = FolderId("f".into());
    assert_eq!(
        sys.links_expected,
        vec![(folder.clone(), vec!["firefox.exe".to_owned()])],
        "la nouvelle fenêtre de Firefox est celle des liens"
    );
    r.on_event(ShellEvent::ProcessExited(dofus), &mut sys);
    deliver_deadline(&mut r, &mut sys);
    assert_eq!(sys.links_closed, vec![folder]);
}

#[test]
fn launched_apps_are_still_closed_after_a_resident_restart() {
    let mut first = resident(config());
    let mut sys = Fake::default();
    let dofus = start(&mut first, &mut sys, DOFUS);
    let saved = first.host.launched.clone().unwrap_or_default();
    assert!(saved.contains(MAP) && !saved.contains(DOFUS), "{saved}");

    // Redémarrage (mise à jour, plantage…) : Map tourne toujours, lancée par l'exécution précédente.
    let mut r = resident(config());
    r.remember(&saved);
    sys.launched.clear();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert!(sys.launched.is_empty(), "rien ne manque");
    assert_eq!(r.host.launched, None, "rien n'a changé : aucune écriture");

    r.on_event(ShellEvent::ProcessExited(dofus), &mut sys);
    deliver_deadline(&mut r, &mut sys);
    let map = sys.running.iter().find(|p| p.image == MAP).map(|p| p.key);
    assert_eq!(sys.closed.first().map(|c| Some(c.0)), Some(map));
}

#[test]
fn a_forgotten_process_or_a_reused_pid_stays_the_users() {
    let mut sys = Fake::default();
    let map = start(&mut resident(Config::default()), &mut sys, MAP);
    let other = ProcessKey {
        pid: map.pid,
        created: map.created + 1,
    };
    let saved = crate::launched::encode(
        [(other, MAP, applinker_core::engine::Origin::AppLinker)].into_iter(),
    );
    let mut r = resident(config());
    r.remember(&saved);
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert_eq!(
        r.host.launched.as_deref(),
        Some(""),
        "mémoire périmée effacée"
    );
    let dofus = start(&mut r, &mut sys, DOFUS);
    r.on_event(ShellEvent::ProcessExited(dofus), &mut sys);
    deliver_deadline(&mut r, &mut sys);
    assert!(
        sys.closed.is_empty(),
        "Map ouverte par l'utilisateur n'est pas fermée"
    );
}

#[test]
fn pausing_cancels_scheduled_force_kills() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(ShellEvent::TogglePause, &mut sys);
    assert_eq!(sys.forced_closes_cancelled, 1);
    r.on_event(ShellEvent::TogglePause, &mut sys);
    assert_eq!(
        sys.forced_closes_cancelled, 1,
        "la reprise ne touche à rien"
    );
}

#[test]
fn force_kill_is_delayed_after_a_polite_close() {
    let mut cfg = config();
    cfg.apps[1].force_kill = true;
    let mut r = resident(cfg);
    let mut sys = Fake::default();
    let dofus = start(&mut r, &mut sys, DOFUS);
    r.on_event(ShellEvent::ProcessExited(dofus), &mut sys);
    deliver_deadline(&mut r, &mut sys);
    assert!(matches!(sys.closed[..], [(_, Some(FORCE_AFTER_MS))]));
}

#[test]
fn failed_launch_is_retried_through_the_deadline() {
    let mut r = resident(config());
    let mut sys = Fake {
        fail: true,
        ..Fake::default()
    };
    start(&mut r, &mut sys, DOFUS);
    for _ in 0..5 {
        deliver_deadline(&mut r, &mut sys);
    }
    assert_eq!(sys.launched.len(), 3, "trois tentatives, pas une de plus");
    assert_eq!(sys.deadline, None);
    assert_eq!(
        sys.notified,
        [(
            "« map » ne s'est pas ouverte".to_owned(),
            "introuvable".to_owned()
        )],
        "une seule notification, après la dernière tentative"
    );
}

#[test]
fn failure_notifications_can_be_turned_off() {
    let mut quiet = config();
    quiet.settings.notify_errors = false;
    let mut r = resident(quiet);
    let mut sys = Fake {
        fail: true,
        ..Fake::default()
    };
    start(&mut r, &mut sys, DOFUS);
    for _ in 0..5 {
        deliver_deadline(&mut r, &mut sys);
    }
    assert!(sys.notified.is_empty());
}

#[test]
fn a_previous_crash_is_announced_once_at_startup() {
    let mut r = resident(config());
    r.announce_crash();
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    r.on_event(ShellEvent::Reconcile { startup: false }, &mut sys);
    assert_eq!(sys.notified.len(), 1);
    assert_eq!(sys.notified[0].0, FR.crashed);
}

#[test]
fn tooltip_counts_open_folders() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    assert_eq!(r.view().tooltip, "App Linker");
    start(&mut r, &mut sys, DOFUS);
    assert_eq!(r.view().tooltip, "App Linker — 1 dossier ouvert");
    assert_eq!(
        labels(&r),
        ["Fermer Dofus"],
        "action du dossier dans le menu"
    );
}

#[test]
fn pause_shows_in_the_tray_and_blocks_triggers() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    assert_eq!(
        r.on_event(ShellEvent::TogglePause, &mut sys),
        Flow::Continue
    );
    assert_eq!(r.view().state, TrayState::Paused);
    assert_eq!(r.view().toggle_label, "Reprendre");
    start(&mut r, &mut sys, DOFUS);
    assert!(sys.launched.is_empty());
    r.on_event(ShellEvent::TogglePause, &mut sys);
    assert_eq!(r.view().state, TrayState::Active);
    assert!(sys.launched.is_empty(), "la reprise ne lance rien");
}

#[test]
fn safety_net_only_when_an_app_starts_without_window() {
    let mut cfg = config();
    cfg.apps[1].starts_without_window = true;
    let mut r = resident(cfg);
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert_eq!(sys.deadline, Some(SAFETY_NET_MS));
    sys.running.push(ProcessInfo {
        key: ProcessKey { pid: 9, created: 1 },
        image: DOFUS.into(),
    });
    deliver_deadline(&mut r, &mut sys);
    assert_eq!(sys.deadline, Some(2 * SAFETY_NET_MS), "réarmé");
    assert!(
        sys.launched.is_empty(),
        "un instantané ne lance jamais rien"
    );
}

#[test]
fn safety_net_sleeps_while_the_windowless_app_is_followed_or_paused() {
    let mut cfg = config();
    cfg.apps[1].starts_without_window = true;
    let mut r = resident(cfg);
    let mut sys = Fake::default();
    let map = start(&mut r, &mut sys, MAP);
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert_eq!(
        sys.deadline, None,
        "app sans fenêtre déjà suivie : aucun instantané"
    );

    sys.now = 1_000;
    sys.running.clear();
    r.on_event(ShellEvent::ProcessExited(map), &mut sys);
    assert_eq!(
        sys.deadline,
        Some(1_000 + SAFETY_NET_MS),
        "elle peut redémarrer sans fenêtre"
    );

    r.on_event(ShellEvent::TogglePause, &mut sys);
    assert_eq!(sys.deadline, None, "suspendu : aucun réveil");
    r.on_event(ShellEvent::TogglePause, &mut sys);
    assert_eq!(sys.deadline, Some(1_000 + SAFETY_NET_MS));
}

#[test]
fn open_and_quit() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Open, &mut sys);
    assert_eq!(r.host.opened, 1);
    assert_eq!(r.on_event(ShellEvent::Quit, &mut sys), Flow::Exit);
}

#[test]
fn unreadable_config_shows_error() {
    let r = Resident::new(&FR, Config::default(), true, Count::default());
    assert_eq!(r.view().state, TrayState::Error);
}

#[test]
fn shell_launched_app_is_found_before_grace_ends_and_closed() {
    let mut cfg = config();
    cfg.apps[1].launch = LaunchTarget::Uri {
        uri: "steam://rungameid/1".into(),
    };
    cfg.apps[1].detect = vec!["Map.exe".into()];
    let grace = Millis::from(cfg.apps[1].grace_ms);
    let mut r = resident(cfg);
    let mut sys = Fake::default();
    let dofus = start(&mut r, &mut sys, DOFUS);
    assert_eq!(
        sys.deadline,
        Some(grace - SHELL_CHECK_BEFORE_GRACE_END_MS),
        "instantané avant la fin de la grâce"
    );
    // Le jeu tourne, mais sa fenêtre n'a pas été vue par le shell hook.
    sys.next_pid += 4;
    let map = ProcessKey {
        pid: sys.next_pid,
        created: 1,
    };
    sys.running.push(ProcessInfo {
        key: map,
        image: MAP.into(),
    });
    deliver_deadline(&mut r, &mut sys);
    assert_eq!(sys.deadline, None, "reconnu : plus d'attente");
    r.on_event(ShellEvent::ProcessExited(dofus), &mut sys);
    deliver_deadline(&mut r, &mut sys);
    assert_eq!(
        sys.closed,
        vec![(map, Some(FORCE_AFTER_MS))],
        "origine App Linker : fermé"
    );
}

#[test]
fn store_apps_need_the_safety_net() {
    let mut cfg = config();
    cfg.apps[1].launch = LaunchTarget::Aumid {
        aumid: "Vendor.Map_1!App".into(),
    };
    cfg.apps[1].detect = vec!["Map.exe".into()];
    let mut r = resident(cfg);
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert_eq!(sys.deadline, Some(SAFETY_NET_MS));
}

#[test]
fn folders_are_listed_and_toggled_from_the_menu() {
    let mut r = Resident::new(
        &FR,
        config(),
        false,
        Count {
            disk: Some(config()),
            ..Count::default()
        },
    );
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert_eq!(r.view().toggles_label, "Dossiers activés");
    assert!(r.view().toggles[0].enabled);

    r.on_event(folder("f", FolderOrder::SetEnabled(false)), &mut sys);
    assert!(!r.view().toggles[0].enabled, "enregistré puis appliqué");
    assert!(
        r.view().actions.is_empty(),
        "un dossier désactivé n'est pas proposé"
    );
    assert!(sys.names.is_empty(), "plus rien à surveiller");
    start(&mut r, &mut sys, DOFUS);
    assert!(
        sys.launched.is_empty(),
        "dossier désactivé : rien ne se passe"
    );

    r.on_event(folder("f", FolderOrder::SetEnabled(true)), &mut sys);
    assert_eq!(sys.names.len(), 2);
    assert!(
        sys.launched.is_empty(),
        "réactivé alors que Dofus tourne : actif, sans lancement en rafale"
    );
}

/// Profil « bureau » actif (le dossier Dofus) et profil « portable » : un dossier Map + Unused.
fn profiled() -> Config {
    let mut cfg = config();
    let mut portable = config().folders.remove(0);
    portable.id = FolderId("p".into());
    portable.name = "Portable".into();
    portable.mode = Mode::Group;
    portable.main_app = None;
    portable.items = vec![AppId("map".into()), AppId("unused".into())];
    cfg.profiles = vec![
        Profile {
            id: ProfileId("bureau".into()),
            name: "Bureau".into(),
            apps: Vec::new(),
            links: Vec::new(),
            folders: Vec::new(),
        },
        Profile {
            id: ProfileId("portable".into()),
            name: "Portable".into(),
            apps: vec![app("map", MAP), app("unused", r"C:\Unused.exe")],
            links: Vec::new(),
            folders: vec![portable],
        },
    ];
    cfg.active_profile = Some(ProfileId("bureau".into()));
    cfg
}

#[test]
fn switching_profile_from_the_menu_launches_and_closes_nothing() {
    let mut r = Resident::new(
        &FR,
        profiled(),
        false,
        Count {
            disk: Some(profiled()),
            ..Count::default()
        },
    );
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    let view = r.view();
    assert_eq!(view.profiles_label, "Profil");
    let shown: Vec<(&str, bool)> = view
        .profiles
        .iter()
        .map(|p| (p.label.as_str(), p.active))
        .collect();
    assert_eq!(shown, [("Bureau", true), ("Portable", false)]);

    start(&mut r, &mut sys, DOFUS);
    assert_eq!(sys.launched, [MAP], "profil bureau : Dofus ouvre Map");
    start(&mut r, &mut sys, MAP);
    sys.launched.clear();

    r.on_event(ShellEvent::Profile(ProfileId("portable".into())), &mut sys);
    assert!(r.view().profiles[1].active, "enregistré puis appliqué");
    assert_eq!(labels(&r), ["Ouvrir Portable\t1/2", "Fermer Portable"]);
    assert!(sys.launched.is_empty(), "rien n'est lancé");
    assert!(sys.closed.is_empty(), "rien n'est fermé");
    assert!(
        !sys.names.contains("dofus.exe"),
        "Dofus n'est plus surveillé"
    );

    r.on_event(ShellEvent::Profile(ProfileId("absent".into())), &mut sys);
    assert!(
        r.view().profiles[1].active,
        "profil inconnu : rien ne change"
    );
}

#[test]
fn a_single_profile_shows_no_profile_menu() {
    assert!(resident(config()).view().profiles.is_empty());
}

#[test]
fn a_folder_that_cannot_be_saved_stays_as_it_was() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(folder("f", FolderOrder::SetEnabled(false)), &mut sys);
    assert!(r.view().toggles[0].enabled);
    r.on_event(folder("absent", FolderOrder::SetEnabled(false)), &mut sys);
}

fn folder(id: &str, order: FolderOrder) -> ShellEvent {
    ShellEvent::Folder {
        folder: FolderId(id.into()),
        order,
    }
}

#[test]
fn a_folder_is_opened_and_closed_from_the_menu() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    assert_eq!(labels(&r), ["Ouvrir Dofus"]);
    r.on_event(folder("f", FolderOrder::Open), &mut sys);
    assert_eq!(
        sys.launched,
        [DOFUS, MAP],
        "la principale, puis ce qu'elle déclenche comme si l'utilisateur l'ouvrait"
    );
    assert_eq!(labels(&r), ["Fermer Dofus"]);
    r.on_event(folder("f", FolderOrder::Close), &mut sys);
    assert_eq!(
        sys.closed.len(),
        2,
        "principale et app liée, ouvertes par App Linker"
    );
}

/// Libellés des actions directes du menu, entrées grisées entre crochets, état après `\t`.
fn labels(r: &Resident<Count>) -> Vec<String> {
    r.view()
        .actions
        .iter()
        .map(|item| {
            let text = item.menu_text();
            if item.enabled {
                text
            } else {
                format!("[{text}]")
            }
        })
        .collect()
}

fn exit_all(r: &mut Resident<Count>, sys: &mut Fake) {
    for info in std::mem::take(&mut sys.running) {
        r.on_event(ShellEvent::ProcessExited(info.key), sys);
    }
}

#[test]
fn menu_follows_the_observed_state_of_the_folder() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert_eq!(labels(&r), ["Ouvrir Dofus"], "fermé");

    start(&mut r, &mut sys, MAP);
    assert_eq!(
        labels(&r),
        ["Ouvrir Dofus\t1/2", "Fermer Dofus"],
        "app liée ouverte à la main : partiel, sans rien lancer"
    );
    assert!(sys.launched.is_empty());

    r.on_event(folder("f", FolderOrder::Open), &mut sys);
    assert_eq!(sys.launched, [DOFUS], "seule l'app manquante est lancée");
    assert_eq!(labels(&r), ["Fermer Dofus"], "ouvert");

    r.on_event(folder("f", FolderOrder::Close), &mut sys);
    assert_eq!(labels(&r), ["[Fermeture de Dofus…]"], "fermeture en cours");
    r.on_event(folder("f", FolderOrder::Close), &mut sys);
    assert_eq!(
        sys.closed.len(),
        1,
        "second clic sans effet : Dofus seul, lancé par App Linker"
    );

    exit_all(&mut r, &mut sys);
    assert_eq!(
        labels(&r),
        ["Ouvrir Dofus"],
        "l'état observé, pas le dernier clic"
    );
}

#[test]
fn menu_shows_a_pending_launch_and_ignores_repeated_clicks() {
    let mut r = resident(config());
    let mut sys = Fake {
        fail: true,
        ..Fake::default()
    };
    let open = folder("f", FolderOrder::Open);
    r.on_event(open.clone(), &mut sys);
    assert_eq!(
        labels(&r),
        ["[Ouverture de Dofus…]"],
        "nouvelle tentative programmée"
    );
    r.on_event(open, &mut sys);
    assert_eq!(
        sys.launched,
        [DOFUS],
        "pas de second lancement pendant l'ouverture"
    );
}

#[test]
fn menu_actions_are_grayed_while_paused() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(ShellEvent::TogglePause, &mut sys);
    assert_eq!(labels(&r), ["[Ouvrir Dofus]"]);
}

#[test]
fn menu_lists_only_enabled_folders_with_apps_but_toggles_every_folder() {
    let mut cfg = config();
    let mut off = cfg.folders[0].clone();
    off.id = FolderId("off".into());
    off.name = "Jeux & co".into();
    off.enabled = false;
    let mut empty = off.clone();
    empty.id = FolderId("empty".into());
    empty.enabled = true;
    empty.mode = Mode::Group;
    empty.main_app = None;
    empty.items.clear();
    cfg.folders.extend([off, empty]);
    let r = resident(cfg);
    let view = r.view();
    assert_eq!(labels(&r), ["Ouvrir Dofus"]);
    assert_eq!(view.actions[0].rank, 0);
    let toggles: Vec<_> = view
        .toggles
        .iter()
        .map(|t| (t.label.as_str(), t.enabled))
        .collect();
    assert_eq!(
        toggles,
        [("Dofus", true), ("Jeux & co", false), ("Jeux & co", true)]
    );
}

mod requests {
    use applinker_ipc::{Phase, Request, Response};

    use super::*;

    fn ask(r: &mut Resident<Count>, sys: &mut Fake, request: &Request) -> Option<Response> {
        let frame = applinker_ipc::encode(request).ok()?;
        applinker_ipc::decode(&r.on_request(&frame, sys).0).ok()
    }

    fn state(r: &mut Resident<Count>, sys: &mut Fake) -> Option<applinker_ipc::State> {
        match ask(r, sys, &Request::State)? {
            Response::State(state) => Some(state),
            _ => None,
        }
    }

    #[test]
    fn state_lists_folders_with_phase_and_running_apps() {
        let mut r = resident(config());
        let mut sys = Fake::default();
        r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
        start(&mut r, &mut sys, DOFUS);
        let state = state(&mut r, &mut sys);
        let folder = state.as_ref().and_then(|s| s.folders.first());
        assert_eq!(folder.map(|f| f.phase), Some(Phase::Active));
        assert_eq!(
            folder.map(|f| f.running.clone()),
            Some(vec!["dofus".to_owned(), "map".to_owned()])
        );
        assert_eq!(state.map(|s| s.paused), Some(false));
    }

    #[test]
    fn quit_answers_then_stops_without_closing_apps() {
        let mut r = resident(config());
        let mut sys = Fake::default();
        r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
        start(&mut r, &mut sys, DOFUS);
        let launched = sys.launched.clone();
        let Ok(frame) = applinker_ipc::encode(&Request::Quit) else {
            panic!("trame");
        };
        let (reply, flow) = r.on_request(&frame, &mut sys);
        assert_eq!(flow, Flow::Exit);
        assert_eq!(
            applinker_ipc::decode::<Response>(&reply).ok(),
            Some(Response::Done)
        );
        assert_eq!(sys.launched, launched);
        assert!(sys.closed.is_empty(), "rien n'est fermé");
        let Ok(state) = applinker_ipc::encode(&Request::State) else {
            panic!("trame");
        };
        assert_eq!(r.on_request(&state, &mut sys).1, Flow::Continue);
    }

    #[test]
    fn open_close_and_pause_act_like_the_tray() {
        let mut r = resident(config());
        let mut sys = Fake::default();
        r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
        let open = Request::OpenFolder { folder: "f".into() };
        assert_eq!(ask(&mut r, &mut sys, &open), Some(Response::Done));
        assert_eq!(sys.launched, [DOFUS, MAP]);
        let close = Request::CloseFolder { folder: "f".into() };
        assert_eq!(ask(&mut r, &mut sys, &close), Some(Response::Done));
        assert_eq!(sys.closed.len(), 2);

        assert_eq!(ask(&mut r, &mut sys, &Request::Pause), Some(Response::Done));
        assert_eq!(state(&mut r, &mut sys).map(|s| s.paused), Some(true));
        assert!(matches!(
            ask(&mut r, &mut sys, &open),
            Some(Response::Error { .. })
        ));
        assert_eq!(
            ask(&mut r, &mut sys, &Request::Resume),
            Some(Response::Done)
        );
        assert_eq!(r.state(), TrayState::Active);
    }

    #[test]
    fn unknown_folder_and_garbage_are_errors() {
        let mut r = resident(config());
        let mut sys = Fake::default();
        let open = Request::OpenFolder {
            folder: "absent".into(),
        };
        assert!(matches!(
            ask(&mut r, &mut sys, &open),
            Some(Response::Error { .. })
        ));
        let reply = applinker_ipc::decode::<Response>(&r.on_request(b"\x03\0\0\0abc", &mut sys).0);
        assert!(matches!(reply, Ok(Response::Error { .. })));
        assert!(sys.launched.is_empty());
    }

    #[test]
    fn reload_applies_the_saved_config_without_launching() {
        let mut r = resident(Config::default());
        let mut sys = Fake::default();
        r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
        assert!(matches!(
            ask(&mut r, &mut sys, &Request::Reload),
            Some(Response::Error { .. })
        ));
        r.host.disk = Some(config());
        assert_eq!(
            ask(&mut r, &mut sys, &Request::Reload),
            Some(Response::Done)
        );
        assert!(sys.names.contains("dofus.exe"));
        assert_eq!(state(&mut r, &mut sys).map(|s| s.folders.len()), Some(1));
        assert!(sys.launched.is_empty());
    }
}

mod activity {
    use applinker_ipc::{ActivityKind, Request, Response};

    use super::*;

    fn activity(r: &mut Resident<Count>, sys: &mut Fake) -> Vec<(ActivityKind, String)> {
        let frame = applinker_ipc::encode(&Request::Activity).unwrap_or_default();
        match r.answer(&frame, sys).0 {
            Response::Activity { entries } => {
                entries.into_iter().map(|e| (e.what, e.name)).collect()
            }
            other => panic!("réponse inattendue : {other:?}"),
        }
    }

    #[test]
    fn opening_and_failures_are_explained() {
        let mut r = resident(config());
        let mut sys = Fake {
            fail: true,
            ..Fake::default()
        };
        start(&mut r, &mut sys, DOFUS);
        for _ in 0..5 {
            deliver_deadline(&mut r, &mut sys);
        }
        assert_eq!(
            activity(&mut r, &mut sys),
            [
                (ActivityKind::FolderOpened, "Dofus".to_owned()),
                (ActivityKind::LaunchFailed, "map".to_owned()),
            ]
        );
    }

    #[test]
    fn launches_and_closes_are_recorded() {
        let mut r = resident(config());
        let mut sys = Fake::default();
        let dofus = start(&mut r, &mut sys, DOFUS);
        r.on_event(ShellEvent::ProcessExited(dofus), &mut sys);
        for _ in 0..3 {
            deliver_deadline(&mut r, &mut sys);
        }
        let kinds: Vec<ActivityKind> = activity(&mut r, &mut sys)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(
            kinds[..2],
            [ActivityKind::FolderOpened, ActivityKind::Launched]
        );
        assert!(kinds.contains(&ActivityKind::Closed), "{kinds:?}");
    }
}

#[test]
fn waking_then_unlocking_reconciles_once() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    sys.now = 600_000;
    r.on_event(ShellEvent::Reconcile { startup: false }, &mut sys);
    sys.now += 2_000;
    r.on_event(ShellEvent::Reconcile { startup: false }, &mut sys);
    assert_eq!(
        sys.snapshots, 2,
        "le déverrouillage suit de près la sortie de veille"
    );
    sys.now += 60_000;
    r.on_event(ShellEvent::Reconcile { startup: false }, &mut sys);
    assert_eq!(sys.snapshots, 3);
}

#[test]
fn links_open_after_the_apps_and_a_missing_browser_is_announced() {
    let mut config = config();
    config.links = vec![
        Link {
            id: LinkId("wiki".into()),
            url: "https://dofus.example/wiki".into(),
            name: None,
            browser: Some("Opera".into()),
        },
        Link {
            id: LinkId("map".into()),
            url: "https://dofus.example/map".into(),
            name: None,
            browser: None,
        },
    ];
    config.folders[0].links = vec![LinkId("map".into()), LinkId("wiki".into())];
    config.folders[0].links_window = LinksWindow::Existing;
    let mut r = resident(config);
    let mut sys = Fake {
        missing: vec!["Opera".into()],
        ..Fake::default()
    };
    start(&mut r, &mut sys, DOFUS);
    assert_eq!(sys.launched, [MAP]);
    assert_eq!(
        sys.links,
        vec![(
            vec![
                "https://dofus.example/map".to_owned(),
                "https://dofus.example/wiki".to_owned()
            ],
            false
        )],
        "dans l'ordre du dossier, onglets de la fenêtre courante"
    );
    assert_eq!(
        sys.notified,
        vec![(
            FR.links_fallback.replace("{}", "Dofus"),
            FR.links_fallback_body.replace("{}", "Opera")
        )]
    );
}

#[test]
fn a_hotkey_opens_then_closes_its_folder_and_a_taken_one_is_announced() {
    let mut config = config();
    config.folders[0].hotkey = Some("Ctrl+Alt+D".into());
    let mut r = resident(config);
    let ctrl_alt_d = Hotkey::parse("Ctrl+Alt+D");
    let mut sys = Fake {
        taken: ctrl_alt_d.into_iter().collect(),
        ..Fake::default()
    };
    r.on_event(ShellEvent::Reconcile { startup: true }, &mut sys);
    assert_eq!(sys.hotkeys, ctrl_alt_d.into_iter().collect::<Vec<_>>());
    assert_eq!(sys.notified[0].0, FR.hotkey_taken);

    r.on_event(ShellEvent::Hotkey(0), &mut sys);
    assert_eq!(sys.launched, [DOFUS, MAP], "dossier fermé : ouvert");
    r.on_event(ShellEvent::Hotkey(0), &mut sys);
    assert_eq!(sys.closed.len(), 2, "dossier ouvert : fermé");
    r.on_event(ShellEvent::Hotkey(7), &mut sys);
}

#[test]
fn the_environment_is_read_only_when_a_folder_has_conditions() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    start(&mut r, &mut sys, DOFUS);
    assert_eq!(sys.environment_reads.get(), 0);

    let mut config = config();
    config.folders[0].conditions = Some(Conditions {
        hours: Some(Hours {
            from: 18 * 60,
            to: 23 * 60,
        }),
        ..Conditions::default()
    });
    let mut r = resident(config);
    let mut sys = Fake::default();
    start(&mut r, &mut sys, DOFUS);
    assert!(sys.environment_reads.get() > 0);
    assert!(sys.launched.is_empty(), "à midi, hors de la plage : rien");
}

#[test]
fn windows_are_arranged_except_the_triggers_and_the_links_window_follows_its_browser() {
    let mut config = config();
    config.links = vec![Link {
        id: LinkId("wiki".into()),
        url: "https://dofus.example/wiki".into(),
        name: None,
        browser: None,
    }];
    let folder = &mut config.folders[0];
    folder.links = vec![LinkId("wiki".into())];
    let place = |target, zone| Placement {
        target,
        display: None,
        zone,
        state: WindowState::Normal,
    };
    folder.placements = vec![
        place(PlacementTarget::App(AppId("dofus".into())), Zone::Full),
        place(PlacementTarget::App(AppId("map".into())), Zone::Left),
        place(PlacementTarget::Links, Zone::Right),
    ];
    folder.foreground = Some(AppId("dofus".into()));
    let mut r = resident(config);
    let mut sys = Fake::default();
    start(&mut r, &mut sys, DOFUS);
    assert_eq!(
        sys.arranged,
        vec![(
            vec![
                (vec!["map.exe".to_owned()], Zone::Left),
                (vec!["firefox.exe".to_owned()], Zone::Right),
            ],
            Some(vec!["dofus.exe".to_owned()])
        )],
        "Dofus, ouvert par l'utilisateur, ne bouge pas mais passe au premier plan"
    );
}

#[test]
fn flyout_shows_each_enabled_folder_with_its_state_and_action() {
    use applinker_platform::flyout::{RowAction, Tone};
    let mut cfg = config();
    let mut off = cfg.folders[0].clone();
    off.id = FolderId("off".into());
    off.enabled = false;
    cfg.folders.push(off);
    cfg.folders[0].auto_launch = false;
    cfg.folders[0].hotkey = Some("Ctrl+Alt+D".into());
    let mut r = resident(cfg);
    let mut sys = Fake::default();
    let closed = r.flyout().unwrap_or_else(|| unreachable!());
    assert_eq!(closed.status, "Actif · aucun dossier ouvert");
    assert_eq!(
        closed.rows.len(),
        1,
        "le dossier désactivé n'a pas de ligne"
    );
    assert_eq!(closed.note, "1 dossier désactivé");
    let row = &closed.rows[0];
    assert_eq!((row.state.as_str(), row.tone), ("2 apps", Tone::Neutral));
    assert_eq!(
        (row.action, row.action_label.as_str()),
        (Some(RowAction::Open), "Ouvrir")
    );
    assert_eq!(row.badge.as_deref(), Some("manuel"));
    assert_eq!(row.hotkey, "Ctrl+Alt+D");
    assert_eq!(row.apps[0].exe.as_deref(), Some(DOFUS));

    r.on_event(
        ShellEvent::Folder {
            folder: FolderId("f".into()),
            order: FolderOrder::Open,
        },
        &mut sys,
    );
    // Le système simulé lance aussitôt : le dossier est ouvert.
    let open = r.flyout().unwrap_or_else(|| unreachable!());
    assert_eq!(open.status, "Actif · 1 dossier ouvert");
    let row = &open.rows[0];
    assert_eq!(
        (row.state.as_str(), row.tone),
        ("2 / 2 en cours", Tone::Running)
    );
    assert_eq!(
        (row.action, row.action_label.as_str()),
        (Some(RowAction::Close), "Fermer")
    );
}

#[test]
fn paused_flyout_explains_and_greys_actions() {
    let mut r = resident(config());
    let mut sys = Fake::default();
    r.on_event(ShellEvent::TogglePause, &mut sys);
    let view = r.flyout().unwrap_or_else(|| unreachable!());
    assert!(view.paused && view.banner.is_some());
    assert_eq!(view.pause_label, "Reprendre");
    assert!(!view.rows[0].enabled);
}
