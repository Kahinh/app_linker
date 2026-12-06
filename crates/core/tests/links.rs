//! Liens web (#46) : ouverts une fois par activation voulue par l'utilisateur, après les apps ;
//! jamais déclencheurs, jamais rouverts par une réconciliation. Leur fenêtre réservée se ferme
//! avec le dossier ; des onglets ajoutés à une fenêtre existante, jamais (#182).

mod common;

use applinker_core::engine::{Command, Event, FolderPhase, ProcessInfo};
use applinker_core::{Config, FolderId, Link, LinkId, LinksWindow, ValidationError};
use common::{Sim, app, closed_keys, group_folder, launch, main_folder};

const A: &str = r"C:\Apps\A.exe";
const B: &str = r"C:\Apps\B.exe";

fn link(id: &str, url: &str) -> Link {
    Link {
        id: LinkId(id.into()),
        url: url.into(),
        name: None,
        browser: None,
    }
}

fn open_links(folder: &str) -> Command {
    Command::OpenLinks(FolderId(folder.into()))
}

fn close_links(folder: &str) -> Command {
    Command::CloseLinks(FolderId(folder.into()))
}

/// `m` : A lance B, puis ouvre deux pages.
fn config() -> Config {
    let mut folder = main_folder("m", "a", &["a", "b"]);
    folder.links = vec![LinkId("l1".into()), LinkId("l2".into())];
    Config {
        apps: vec![app("a", A), app("b", B)],
        folders: vec![folder],
        links: vec![
            link("l1", "https://exemple.com"),
            link("l2", "https://exemple.org/a?b=c"),
        ],
        ..Config::default()
    }
}

#[test]
fn links_open_once_after_the_apps_when_the_user_opens_the_trigger() {
    let mut sim = Sim::new(config());
    let (a, out) = sim.start(A);
    assert_eq!(out, vec![launch("b"), open_links("m")]);
    sim.complete_launch("b", B);

    // Réouverture pendant le délai de fermeture : même activation, rien de rouvert.
    sim.exit(a);
    sim.advance(1_000);
    let (_, out) = sim.start(A);
    assert!(out.is_empty(), "{out:?}");

    // « Ouvrir le dossier » déjà ouvert : seulement ce qui manque, pas les pages.
    let out = sim.send(Event::OpenFolder(FolderId("m".into())));
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn a_new_activation_opens_the_links_again() {
    let mut sim = Sim::new(config());
    let (a, _) = sim.start(A);
    let b = sim.complete_launch("b", B);
    sim.exit(a);
    let out = sim.advance(10_000);
    assert_eq!(closed_keys(&out), vec![b]);
    sim.exit(b);
    assert_eq!(sim.phase("m"), FolderPhase::Idle);

    let (_, out) = sim.start(A);
    assert_eq!(out, vec![launch("b"), open_links("m")]);
}

#[test]
fn the_dedicated_links_window_closes_with_the_folder() {
    let mut sim = Sim::new(config());
    let (a, _) = sim.start(A);
    let b = sim.complete_launch("b", B);
    sim.exit(a);
    let out = sim.advance(10_000);
    assert!(out.contains(&close_links("m")), "{out:?}");
    sim.exit(b);

    // « Fermer le dossier » aussi.
    sim.start(A);
    sim.complete_launch("b", B);
    let out = sim.send(Event::CloseFolder(FolderId("m".into())));
    assert!(out.contains(&close_links("m")), "{out:?}");
}

#[test]
fn tabs_added_to_an_existing_window_are_never_closed() {
    let mut config = config();
    config.folders[0].links_window = LinksWindow::Existing;
    let mut sim = Sim::new(config);
    let (a, _) = sim.start(A);
    sim.complete_launch("b", B);
    sim.exit(a);
    let out = sim.advance(10_000);
    assert!(!out.contains(&close_links("m")), "{out:?}");
}

#[test]
fn reconciliation_never_reopens_the_links() {
    let mut config = config();
    config.settings.launch_on_startup_reconcile = true;
    let mut sim = Sim::new(config);
    let processes = vec![ProcessInfo {
        key: applinker_core::engine::ProcessKey { pid: 8, created: 1 },
        image: A.into(),
    }];
    let out = sim.send(Event::Reconcile {
        processes,
        startup: true,
    });
    assert!(
        !out.contains(&open_links("m")),
        "redémarrage d'App Linker : les pages déjà ouvertes ne sont pas rouvertes ({out:?})"
    );
}

#[test]
fn a_folder_of_one_app_and_links_is_valid_and_opens_its_links() {
    let mut config = config();
    config.folders = vec![group_folder("g", &["a"])];
    config.folders[0].links = vec![LinkId("l1".into())];
    assert!(config.validate().is_ok());
    let mut sim = Sim::new(config);
    let (_, out) = sim.start(A);
    assert_eq!(out, vec![open_links("g")]);
}

#[test]
fn links_are_validated() {
    let mut config = config();
    config.links.push(link("l1", "https://double.example"));
    config.links.push(link("js", "javascript:alert(1)"));
    config.folders[0].links.push(LinkId("absent".into()));
    config.folders[0].links.push(LinkId("l2".into()));
    let errors = config.validate().err().unwrap_or_default();
    let m = FolderId("m".into());
    for expected in [
        ValidationError::DuplicateLink(LinkId("l1".into())),
        ValidationError::UnsafeLink(LinkId("js".into())),
        ValidationError::UnknownLink {
            folder: m.clone(),
            link: LinkId("absent".into()),
        },
        ValidationError::DuplicateLinkInFolder {
            folder: m,
            link: LinkId("l2".into()),
        },
    ] {
        assert!(errors.contains(&expected), "{expected:?} dans {errors:?}");
    }

    let mut only_links = Config {
        links: vec![
            link("l1", "https://exemple.com"),
            link("l2", "https://b.example"),
        ],
        ..Config::default()
    };
    let mut folder = group_folder("g", &["x"]);
    folder.items.clear();
    folder.links = vec![LinkId("l1".into()), LinkId("l2".into())];
    only_links.folders = vec![folder];
    assert!(
        only_links
            .validate()
            .err()
            .unwrap_or_default()
            .contains(&ValidationError::TooFewItems(FolderId("g".into()))),
        "un lien ne déclenche rien : il faut une app"
    );
}
