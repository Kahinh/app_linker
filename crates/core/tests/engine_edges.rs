//! Cas limites relevés par l'audit (#139) : lancement abandonné pendant la fenêtre de grâce,
//! ouverture manuelle d'un dossier dont le déclencheur a été lancé par App Linker.

mod common;

use applinker_core::engine::{Command, Event, FolderPhase, ProcessInfo, ProcessKey};
use applinker_core::{Config, FolderId};
use common::{Sim, app, closed_keys, id, launch, main_folder};

const A: &str = r"C:\Apps\A.exe";
const B: &str = r"C:\Apps\B.exe";
const C: &str = r"C:\Apps\C.exe";

/// `m` : A lance B.
fn launcher_config() -> Config {
    Config {
        apps: vec![app("a", A), app("b", B)],
        folders: vec![main_folder("m", "a", &["a", "b"])],
        ..Config::default()
    }
}

#[test]
fn an_app_appearing_after_its_folder_closed_is_closed_at_once() {
    let mut sim = Sim::new(launcher_config());
    let (a, out) = sim.start(A);
    assert_eq!(out, vec![launch("b")]);
    // Lancé (un launcher, par exemple) : le jeu n'est pas encore apparu.
    assert!(sim.send(Event::Launched(id("b"))).is_empty());
    sim.exit(a);
    sim.advance(5_000);
    assert_eq!(sim.phase("m"), FolderPhase::Idle, "rien à fermer encore");

    let (b, out) = sim.start(B);
    assert_eq!(
        closed_keys(&out),
        vec![b],
        "sans dossier pour le fermer plus tard, il est refermé aussitôt"
    );
    assert!(matches!(out[..], [Command::Close { force: false, .. }]));
}

#[test]
fn an_app_appearing_after_its_folder_reopened_is_kept() {
    let mut sim = Sim::new(launcher_config());
    let (a, _) = sim.start(A);
    sim.send(Event::Launched(id("b")));
    sim.exit(a);
    sim.advance(1_000);
    let (_, out) = sim.start(A);
    assert!(
        out.is_empty(),
        "réouverture pendant le délai : rien à relancer"
    );
    let (_, out) = sim.start(B);
    assert!(out.is_empty(), "le dossier veut de nouveau B : {out:?}");
    assert_eq!(sim.phase("m"), FolderPhase::Active);
}

#[test]
fn an_abandoned_launch_is_not_closed_while_paused() {
    let mut sim = Sim::new(launcher_config());
    sim.start(A);
    sim.send(Event::Launched(id("b")));
    sim.send(Event::Pause);
    let (_, out) = sim.start(B);
    assert!(out.is_empty(), "suspendu : App Linker ne touche à rien");
}

/// `m1` : A lance B ; `m2` : B lance C.
fn chained_config() -> Config {
    Config {
        apps: vec![app("a", A), app("b", B), app("c", C)],
        folders: vec![
            main_folder("m1", "a", &["a", "b"]),
            main_folder("m2", "b", &["b", "c"]),
        ],
        ..Config::default()
    }
}

fn running(sim_keys: &[(ProcessKey, &str)]) -> Vec<ProcessInfo> {
    sim_keys
        .iter()
        .map(|(key, image)| ProcessInfo {
            key: *key,
            image: (*image).into(),
        })
        .collect()
}

#[test]
fn opening_a_folder_whose_trigger_app_linker_launched_survives_reconciliation() {
    let mut sim = Sim::new(chained_config());
    let (a, _) = sim.start(A);
    let b = sim.complete_launch("b", B);
    assert_eq!(
        sim.phase("m2"),
        FolderPhase::Idle,
        "B lancée par App Linker ne déclenche pas"
    );

    // « Ouvrir » m2 : B tourne déjà, elle devient le choix de l'utilisateur.
    let out = sim.send(Event::OpenFolder(FolderId("m2".into())));
    assert_eq!(out, vec![launch("c")]);
    let c = sim.complete_launch("c", C);
    assert_eq!(sim.phase("m2"), FolderPhase::Active);

    // Déverrouillage : la réconciliation trouve toujours un déclencheur à m2.
    let processes = running(&[(a, A), (b, B), (c, C)]);
    sim.send(Event::Reconcile {
        processes,
        startup: false,
    });
    assert_eq!(sim.phase("m2"), FolderPhase::Active);

    // A fermée : m1 se ferme, mais B reste, requise par m2.
    sim.exit(a);
    let out = sim.advance(5_000);
    assert!(closed_keys(&out).is_empty(), "B requise par m2 : {out:?}");
    // « Fermer » m2 : B et C, lancées par App Linker, se ferment.
    let out = sim.send(Event::CloseFolder(FolderId("m2".into())));
    assert_eq!(closed_keys(&out), vec![b, c]);
}
