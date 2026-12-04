//! Placement des fenêtres (#69) et premier plan (#160) : demandés une fois par activation voulue
//! par l'utilisateur, après les lancements et les liens ; jamais la fenêtre de son déclencheur.

mod common;

use applinker_core::engine::{Command, Event, ProcessInfo, ProcessKey};
use applinker_core::placement::{Placement, PlacementTarget, WindowState, Zone};
use applinker_core::{Config, FolderId, ValidationError};
use common::{Sim, app, group_folder, id, launch};

const A: &str = r"C:\Apps\A.exe";
const B: &str = r"C:\Apps\B.exe";

fn placed(app: &str, zone: Zone) -> Placement {
    Placement {
        target: PlacementTarget::App(id(app)),
        display: None,
        zone,
        state: WindowState::Normal,
    }
}

/// Groupe A + B : côte à côte, B au premier plan.
fn config() -> Config {
    let mut folder = group_folder("g", &["a", "b"]);
    folder.placements = vec![placed("a", Zone::Left), placed("b", Zone::Right)];
    folder.foreground = Some(id("b"));
    Config {
        apps: vec![app("a", A), app("b", B)],
        folders: vec![folder],
        ..Config::default()
    }
}

fn arrange(trigger: Option<&str>) -> Command {
    Command::Arrange {
        folder: FolderId("g".into()),
        trigger: trigger.map(id),
    }
}

#[test]
fn windows_are_arranged_once_after_the_launches_except_the_trigger() {
    let mut sim = Sim::new(config());
    let (a, out) = sim.start(A);
    assert_eq!(out, vec![launch("b"), arrange(Some("a"))]);
    sim.complete_launch("b", B);
    sim.exit(a);
    sim.advance(1_000);
    let (_, out) = sim.start(A);
    assert!(
        out.is_empty(),
        "même activation : rien de replacé ({out:?})"
    );
}

#[test]
fn manual_opening_arranges_every_window_and_reconciliation_none() {
    let mut sim = Sim::new(config());
    let out = sim.send(Event::OpenFolder(FolderId("g".into())));
    assert_eq!(out, vec![launch("a")]);
    sim.send(Event::Launched(id("a")));
    let (_, out) = sim.start(A);
    assert_eq!(
        out,
        vec![launch("b"), arrange(None)],
        "déclencheur ouvert par App Linker : placé aussi"
    );

    let mut config = config();
    config.settings.launch_on_startup_reconcile = true;
    let mut sim = Sim::new(config);
    let out = sim.send(Event::Reconcile {
        processes: vec![ProcessInfo {
            key: ProcessKey { pid: 8, created: 1 },
            image: A.into(),
        }],
        startup: true,
    });
    assert_eq!(
        out,
        vec![launch("b")],
        "redémarrage : les fenêtres de l'utilisateur ne bougent pas"
    );
}

#[test]
fn placements_and_foreground_are_validated() {
    let mut config = config();
    config.folders[0].placements.push(placed("a", Zone::Full));
    config.folders[0].foreground = Some(id("x"));
    let errors = config.validate().err().unwrap_or_default();
    let g = FolderId("g".into());
    assert!(
        errors.contains(&ValidationError::InvalidPlacement(g.clone())),
        "{errors:?}"
    );
    assert!(errors.contains(&ValidationError::InvalidForeground(g.clone())));

    let mut config = self::config();
    config.folders[0].placements = vec![Placement {
        target: PlacementTarget::Links,
        ..placed(
            "a",
            Zone::Custom {
                x: 0,
                y: 0,
                w: 10,
                h: 500,
            },
        )
    }];
    let errors = config.validate().err().unwrap_or_default();
    assert_eq!(
        errors,
        vec![ValidationError::InvalidPlacement(g)],
        "pas de liens, zone trop petite"
    );
}
