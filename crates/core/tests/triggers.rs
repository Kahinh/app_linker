//! Déclenchement avancé (#66) : cascade opt-in, conditions d'activation.

mod common;

use applinker_core::engine::{Event, FolderPhase};
use applinker_core::trigger::{Conditions, Environment, Hours};
use applinker_core::{Config, FolderId, ValidationError};
use common::{Sim, app, closed_keys, group_folder, launch, main_folder};

const A: &str = r"C:\Apps\A.exe";
const B: &str = r"C:\Apps\B.exe";
const C: &str = r"C:\Apps\C.exe";

/// `jeu` : A lance B ; `outils` : B lance C.
fn chain(cascade: bool) -> Config {
    let mut jeu = main_folder("jeu", "a", &["a", "b"]);
    jeu.cascade = cascade;
    Config {
        apps: vec![app("a", A), app("b", B), app("c", C)],
        folders: vec![jeu, main_folder("outils", "b", &["b", "c"])],
        ..Config::default()
    }
}

#[test]
fn without_cascade_what_app_linker_opens_triggers_nothing() {
    let mut sim = Sim::new(chain(false));
    let (_, out) = sim.start(A);
    assert_eq!(out, vec![launch("b")]);
    sim.complete_launch("b", B);
    assert_eq!(sim.phase("outils"), FolderPhase::Idle);
}

#[test]
fn cascade_lets_launched_apps_trigger_other_folders() {
    let mut sim = Sim::new(chain(true));
    sim.start(A);
    sim.send(Event::Launched(common::id("b")));
    let (b, out) = sim.start(B);
    assert_eq!(out, vec![launch("c")], "B ouverte par App Linker ouvre C");
    assert_eq!(sim.phase("outils"), FolderPhase::Active);
    let c = sim.complete_launch("c", C);

    // B est encore requise par `outils` : `jeu` ne la ferme pas ; `outils` la suit.
    sim.exit(b);
    let out = sim.advance(10_000);
    assert_eq!(closed_keys(&out), vec![c]);
}

#[test]
fn cascade_cycles_are_refused() {
    let mut config = chain(true);
    config.folders[1].cascade = true;
    config.folders[1].items.push(common::id("a"));
    let errors = config.validate().err().unwrap_or_default();
    for id in ["jeu", "outils"] {
        assert!(errors.contains(&ValidationError::CascadeCycle(FolderId(id.into()))));
    }
    config.folders[1].cascade = false;
    assert!(config.validate().is_ok(), "un seul sens : pas de cycle");
}

fn evenings() -> Conditions {
    Conditions {
        hours: Some(Hours {
            from: 18 * 60,
            to: 23 * 60,
        }),
        ..Conditions::default()
    }
}

fn at(minute: u16) -> Option<Environment> {
    Some(Environment {
        minute,
        weekday: 3,
        on_ac_power: true,
        displays: 1,
    })
}

#[test]
fn conditions_gate_triggers_but_not_manual_opening() {
    let mut config = Config {
        apps: vec![app("a", A), app("b", B)],
        folders: vec![group_folder("g", &["a", "b"])],
        ..Config::default()
    };
    config.folders[0].conditions = Some(evenings());
    let mut sim = Sim::new(config);
    assert!(sim.engine.needs_environment());

    sim.engine.set_environment(at(9 * 60));
    let (a, out) = sim.start(A);
    assert!(out.is_empty(), "le matin, rien ne s'ouvre : {out:?}");
    assert_eq!(sim.phase("g"), FolderPhase::Idle);
    // Hors conditions, un changement de configuration n'active pas non plus le dossier : ses
    // apps ouvertes par l'utilisateur ne seront jamais fermées par lui.
    let config = sim.engine.config().clone();
    sim.send(Event::ConfigChanged(config));
    assert_eq!(sim.phase("g"), FolderPhase::Idle);

    let out = sim.send(Event::OpenFolder(FolderId("g".into())));
    assert_eq!(out, vec![launch("b")], "« Ouvrir le dossier » passe outre");
    sim.exit(a);

    let mut sim = Sim::new(sim.engine.config().clone());
    sim.engine.set_environment(at(20 * 60));
    let (_, out) = sim.start(A);
    assert_eq!(out, vec![launch("b")], "le soir, le dossier s'ouvre");
}

#[test]
fn invalid_conditions_and_hotkeys_are_refused() {
    let mut config = chain(false);
    config.folders[0].conditions = Some(Conditions {
        days: vec![0],
        ..Conditions::default()
    });
    config.folders[0].hotkey = Some("Ctrl+Alt+J".into());
    config.folders[1].hotkey = Some("alt+ctrl+j".into());
    let errors = config.validate().err().unwrap_or_default();
    assert!(errors.contains(&ValidationError::InvalidConditions(FolderId("jeu".into()))));
    assert!(errors.contains(&ValidationError::DuplicateHotkey(FolderId("outils".into()))));
    config.folders[1].hotkey = Some("J".into());
    let errors = config.validate().err().unwrap_or_default();
    assert!(errors.contains(&ValidationError::InvalidHotkey(FolderId("outils".into()))));
}
