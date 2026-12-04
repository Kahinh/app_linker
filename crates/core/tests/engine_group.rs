//! Scénarios du mode Groupe et des dossiers croisés (`docs/spec.md` §7, S6–S11).

mod common;

use applinker_core::engine::{Command, Event, FolderPhase, ProcessKey};
use applinker_core::{ClosePolicy, Config, Folder};
use common::{Sim, app, closed_keys, group_folder, launch, main_folder};

const A: &str = r"C:\Apps\A.exe";
const B: &str = r"C:\Apps\B.exe";
const C: &str = r"C:\Apps\C.exe";
const D: &str = r"C:\Apps\D.exe";

fn config(folders: Vec<Folder>) -> Config {
    Config {
        apps: vec![app("a", A), app("b", B), app("c", C)],
        folders,
        ..Config::default()
    }
}

fn group(policy: ClosePolicy) -> Config {
    let mut folder = group_folder("g", &["a", "b", "c"]);
    folder.close_policy = Some(policy);
    config(vec![folder])
}

/// L'utilisateur ouvre B ; App Linker lance A puis C.
fn open_b(sim: &mut Sim) -> [ProcessKey; 3] {
    let (b, out) = sim.start(B);
    assert_eq!(out, vec![launch("a"), launch("c")], "ordre du dossier");
    let a = sim.complete_launch("a", A);
    let c = sim.complete_launch("c", C);
    [a, b, c]
}

#[test]
fn s6_opening_any_item_launches_the_others() {
    let mut sim = Sim::new(group(ClosePolicy::AnyApp));
    open_b(&mut sim);
    assert_eq!(sim.phase("g"), FolderPhase::Active);
}

#[test]
fn s7_closing_any_app_closes_the_others_once_without_loop() {
    let mut sim = Sim::new(group(ClosePolicy::AnyApp));
    let [a, b, c] = open_b(&mut sim);
    sim.exit(a);
    let out = sim.advance(5_000);
    assert_eq!(closed_keys(&out), vec![b, c]);
    assert!(
        out.iter().all(
            |cmd| !matches!(cmd, Command::Close { process, force: true, .. } if process.key == b)
        ),
        "B, ouverte par l'utilisateur, n'est jamais tuée"
    );
    assert!(sim.exit(b).is_empty());
    assert!(
        sim.exit(c).is_empty(),
        "les fermetures ne redéclenchent rien"
    );
    assert!(sim.advance(60_000).is_empty());
    assert_eq!(sim.phase("g"), FolderPhase::Idle);
}

#[test]
fn s8_s9_last_trigger_waits_for_the_apps_the_user_opened() {
    let mut sim = Sim::new(group(ClosePolicy::LastTrigger));
    let [a, b, c] = open_b(&mut sim);
    sim.exit(a);
    assert!(sim.advance(60_000).is_empty(), "S8 : fermer A ne fait rien");
    assert_eq!(sim.phase("g"), FolderPhase::Active);
    sim.exit(b);
    assert_eq!(
        closed_keys(&sim.advance(5_000)),
        vec![c],
        "S9 : A n'est pas relancée, C est fermée"
    );
}

#[test]
fn apps_launched_by_app_linker_never_trigger() {
    let mut cfg = group(ClosePolicy::AnyApp);
    cfg.folders = vec![
        main_folder("m", "a", &["a", "b"]),
        group_folder("g", &["b", "c"]),
    ];
    let mut sim = Sim::new(cfg);
    let (_, out) = sim.start(A);
    assert_eq!(out, vec![launch("b")]);
    sim.complete_launch("b", B);
    assert_eq!(sim.phase("g"), FolderPhase::Idle, "pas de cascade");
}

#[test]
fn reopening_during_the_delay_cancels_the_close() {
    let mut sim = Sim::new(group(ClosePolicy::AnyApp));
    let [a, ..] = open_b(&mut sim);
    sim.exit(a);
    sim.advance(2_000);
    let (_, out) = sim.start(A);
    assert!(out.is_empty(), "rien n'est relancé");
    assert!(sim.advance(60_000).is_empty());
    assert_eq!(sim.phase("g"), FolderPhase::Active);
}

#[test]
fn never_policy_lets_the_group_rest_when_its_triggers_are_gone() {
    let mut sim = Sim::new(group(ClosePolicy::Never));
    let [a, b, _] = open_b(&mut sim);
    sim.exit(a);
    assert_eq!(sim.phase("g"), FolderPhase::Active);
    sim.exit(b);
    assert!(sim.advance(60_000).is_empty());
    assert_eq!(sim.phase("g"), FolderPhase::Idle);
}

#[test]
fn s10_opening_x_launches_the_group_and_the_main_folder_items() {
    let mut f1 = group_folder("f1", &["a", "b"]);
    f1.close_policy = Some(ClosePolicy::AnyApp);
    let f2 = main_folder("f2", "a", &["a", "c"]);
    let mut sim = Sim::new(config(vec![f1, f2]));
    let (a, out) = sim.start(A);
    assert_eq!(out, vec![launch("b"), launch("c")]);
    let b = sim.complete_launch("b", B);
    let c = sim.complete_launch("c", C);
    sim.exit(a);
    let mut closed = closed_keys(&sim.advance(5_000));
    closed.sort();
    assert_eq!(closed, vec![b, c], "fermer X ferme Y et Z");
}

#[test]
fn s11_app_required_by_another_active_folder_is_kept() {
    let mut f1 = group_folder("f1", &["a", "b"]);
    f1.close_policy = Some(ClosePolicy::AnyApp);
    let f2 = main_folder("f2", "a", &["a", "c"]);
    let f3 = main_folder("f3", "d", &["d", "b"]);
    let mut cfg = config(vec![f1, f2, f3]);
    cfg.apps.push(app("d", D));
    let mut sim = Sim::new(cfg);
    sim.start(D);
    sim.complete_launch("b", B);
    let (a, out) = sim.start(A);
    assert_eq!(out, vec![launch("c")], "B tourne déjà");
    let c = sim.complete_launch("c", C);
    sim.exit(a);
    assert_eq!(
        closed_keys(&sim.advance(5_000)),
        vec![c],
        "Z fermée, Y conservée pour F3"
    );
}

// #22 : résolution entre dossiers.

#[test]
fn a_main_app_launched_by_app_linker_does_not_cascade() {
    let mut cfg = group(ClosePolicy::AnyApp);
    cfg.folders = vec![
        group_folder("g", &["a", "b"]),
        main_folder("m", "b", &["b", "c"]),
    ];
    let mut sim = Sim::new(cfg);
    let (_, out) = sim.start(A);
    assert_eq!(out, vec![launch("b")]);
    sim.complete_launch("b", B);
    assert!(sim.advance(60_000).is_empty(), "C n'est pas lancée");
    assert_eq!(sim.phase("m"), FolderPhase::Idle);
    let (_, out) = sim.start(B);
    assert_eq!(
        out,
        vec![launch("c")],
        "une B ouverte par l'utilisateur déclenche"
    );
}

#[test]
fn an_app_wanted_by_two_folders_at_once_is_launched_once() {
    let cfg = config(vec![
        group_folder("g", &["a", "c"]),
        main_folder("m", "a", &["a", "b", "c"]),
    ]);
    let mut sim = Sim::new(cfg);
    let (_, out) = sim.start(A);
    assert_eq!(out, vec![launch("c"), launch("b")]);
}

#[test]
fn disabling_a_running_group_closes_nothing() {
    let mut sim = Sim::new(group(ClosePolicy::AnyApp));
    let [a, ..] = open_b(&mut sim);
    let mut cfg = sim.engine.config().clone();
    cfg.folders[0].enabled = false;
    assert!(sim.send(Event::ConfigChanged(cfg)).is_empty());
    assert_eq!(sim.phase("g"), FolderPhase::Idle);
    sim.exit(a);
    assert!(sim.advance(60_000).is_empty());
}

// Banc de cycles (#38) : un dossier Principal et un Groupe partagent une app.

const MAIN: &str = r"C:\Apps\Main.exe";
const TOOL: &str = r"C:\Apps\Tool.exe";
const SHARED: &str = r"C:\Apps\Shared.exe";
const GROUP: &str = r"C:\Apps\Group.exe";

fn shared_config() -> Config {
    let mut groupe = group_folder("g", &["group", "shared"]);
    groupe.close_policy = Some(ClosePolicy::LastTrigger);
    let mut cfg = Config {
        apps: vec![
            app("main", MAIN),
            app("tool", TOOL),
            app("shared", SHARED),
            app("group", GROUP),
        ],
        folders: vec![
            main_folder("p", "main", &["main", "tool", "shared"]),
            groupe,
        ],
        ..Config::default()
    };
    cfg.settings.close_delay_ms = 0;
    cfg
}

/// Un cycle du banc ; `accounts` principales ouvertes (multicompte).
fn bench_cycle(sim: &mut Sim, accounts: usize) {
    let (first, out) = sim.start(MAIN);
    assert_eq!(out, vec![launch("tool"), launch("shared")]);
    let tool = sim.complete_launch("tool", TOOL);
    let shared = sim.complete_launch("shared", SHARED);
    let mut mains = vec![first];
    for _ in 1..accounts {
        let (another, out) = sim.start(MAIN);
        assert!(out.is_empty(), "multicompte : rien de plus à lancer");
        mains.push(another);
    }
    let (group, out) = sim.start(GROUP);
    assert!(out.is_empty(), "l'app partagée tourne déjà");
    let mut out = Vec::new();
    for main in mains {
        out.extend(sim.exit(main));
    }
    out.extend(sim.advance(1));
    assert_eq!(
        closed_keys(&out),
        vec![tool],
        "l'app partagée reste : le Groupe la requiert"
    );
    sim.exit(tool);
    let mut out = sim.exit(group);
    out.extend(sim.advance(1));
    assert_eq!(
        closed_keys(&out),
        vec![shared],
        "le Groupe ferme l'app partagée"
    );
    sim.exit(shared);
    assert_eq!(sim.phase("p"), FolderPhase::Idle);
    assert_eq!(sim.phase("g"), FolderPhase::Idle);
}

#[test]
fn shared_app_follows_the_last_folder_that_needs_it_cycle_after_cycle() {
    let mut sim = Sim::new(shared_config());
    for cycle in 0..100 {
        bench_cycle(&mut sim, 1 + cycle % 2);
        sim.advance(1_000);
    }
}
