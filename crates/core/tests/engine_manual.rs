//! Actions manuelles (#58) : « Ouvrir le dossier » et « Fermer le dossier ».

mod common;

use applinker_core::engine::{Command, Event, FolderPhase};
use applinker_core::{ClosePolicy, Config, FolderId};
use common::{Sim, app, closed_keys, group_folder, launch, main_folder};

const A: &str = r"C:\Apps\A.exe";
const B: &str = r"C:\Apps\B.exe";
const C: &str = r"C:\Apps\C.exe";

fn config() -> Config {
    let mut group = group_folder("g", &["b", "c"]);
    group.close_policy = Some(ClosePolicy::LastTrigger);
    Config {
        apps: vec![app("a", A), app("b", B), app("c", C)],
        folders: vec![main_folder("m", "a", &["a", "b"]), group],
        ..Config::default()
    }
}

fn open(sim: &mut Sim, folder: &str) -> Vec<Command> {
    sim.send(Event::OpenFolder(FolderId(folder.into())))
}

fn close(sim: &mut Sim, folder: &str) -> Vec<Command> {
    sim.send(Event::CloseFolder(FolderId(folder.into())))
}

#[test]
fn opening_a_main_folder_launches_its_main_app_then_the_rest() {
    let mut sim = Sim::new(config());
    assert_eq!(open(&mut sim, "m"), vec![launch("a")]);
    sim.send(Event::Launched(common::id("a")));
    let (_, out) = sim.start(A);
    assert_eq!(
        out,
        vec![launch("b")],
        "la principale déclenche comme si l'utilisateur l'ouvrait"
    );
    sim.complete_launch("b", B);
    assert_eq!(sim.phase("m"), FolderPhase::Active);
    assert_eq!(
        sim.phase("g"),
        FolderPhase::Idle,
        "B lancée par App Linker ne déclenche pas g"
    );
}

#[test]
fn closing_a_folder_closes_what_app_linker_opened_including_the_main_app() {
    let mut sim = Sim::new(config());
    open(&mut sim, "m");
    sim.send(Event::Launched(common::id("a")));
    let (a, _) = sim.start(A);
    let b = sim.complete_launch("b", B);
    let out = close(&mut sim, "m");
    assert_eq!(closed_keys(&out), vec![a, b]);
    sim.exit(a);
    sim.exit(b);
    assert!(
        sim.advance(60_000).is_empty(),
        "aucune relance, aucune boucle"
    );
    assert_eq!(sim.phase("m"), FolderPhase::Idle);
}

#[test]
fn closing_a_folder_never_touches_what_the_user_opened() {
    let mut sim = Sim::new(config());
    let (_, out) = sim.start(A);
    assert_eq!(out, vec![launch("b")]);
    let b = sim.complete_launch("b", B);
    assert_eq!(
        closed_keys(&close(&mut sim, "m")),
        vec![b],
        "A, ouverte par l'utilisateur, reste"
    );
}

#[test]
fn closing_respects_apps_required_by_another_active_folder() {
    let mut sim = Sim::new(config());
    sim.start(C);
    sim.complete_launch("b", B);
    assert_eq!(sim.phase("g"), FolderPhase::Active);
    open(&mut sim, "m");
    sim.send(Event::Launched(common::id("a")));
    let (a, out) = sim.start(A);
    assert!(out.is_empty(), "B tourne déjà");
    assert_eq!(
        closed_keys(&close(&mut sim, "m")),
        vec![a],
        "B reste pour g"
    );
}

#[test]
fn opening_an_open_folder_relaunches_only_what_is_missing() {
    let mut sim = Sim::new(config());
    let (_, _) = sim.start(A);
    let b = sim.complete_launch("b", B);
    assert!(open(&mut sim, "m").is_empty(), "tout est ouvert");
    sim.exit(b);
    assert_eq!(open(&mut sim, "m"), vec![launch("b")]);
}

#[test]
fn opening_a_group_launches_its_first_item_as_a_user_choice() {
    let mut sim = Sim::new(config());
    assert_eq!(open(&mut sim, "g"), vec![launch("b")]);
    sim.send(Event::Launched(common::id("b")));
    let (b, out) = sim.start(B);
    assert_eq!(out, vec![launch("c")]);
    let c = sim.complete_launch("c", C);
    sim.exit(b);
    assert_eq!(
        closed_keys(&sim.advance(5_000)),
        vec![c],
        "lastTrigger : B ouverte à la demande comptait comme un choix de l'utilisateur"
    );
}

#[test]
fn manual_actions_are_ignored_while_paused_or_for_disabled_folders() {
    let mut cfg = config();
    cfg.folders[1].enabled = false;
    let mut sim = Sim::new(cfg);
    assert!(open(&mut sim, "g").is_empty());
    sim.send(Event::Pause);
    assert!(open(&mut sim, "m").is_empty());
    assert!(close(&mut sim, "m").is_empty());
}
