//! Lancement idempotent (#137) : une app déjà ouverte, ou déjà en cours de lancement, n'est
//! jamais lancée une seconde fois ; seule manque ce qui manque. La vérification se fait sur
//! l'état que tient déjà le moteur (processus suivis, lancements en cours), sans énumération.

mod common;

use applinker_core::engine::{Event, FolderPhase};
use applinker_core::{Config, FolderId};
use common::{Sim, app, group_folder, launch, main_folder};

const MAIN: &str = r"C:\Games\Main.exe";
const MAP: &str = r"C:\Tools\Map.exe";
const VOICE: &str = r"C:\Tools\Voice.exe";
/// Même nom de fichier que `MAP`, ailleurs : un autre programme.
const OTHER_MAP: &str = r"D:\Autre\Map.exe";

fn config() -> Config {
    Config {
        apps: vec![app("main", MAIN), app("map", MAP), app("voice", VOICE)],
        folders: vec![main_folder("f", "main", &["main", "map", "voice"])],
        ..Config::default()
    }
}

#[test]
fn only_the_linked_apps_that_are_missing_start() {
    let mut sim = Sim::new(config());
    let (map, out) = sim.start(MAP);
    assert!(out.is_empty(), "une app liée ne déclenche rien");
    let (_, out) = sim.start(MAIN);
    assert_eq!(
        out,
        vec![launch("voice")],
        "Map tourne déjà : seule Voice démarre"
    );
    assert!(
        sim.advance(60_000).is_empty(),
        "aucune commande ne touche Map (ni relance, ni fermeture, ni premier plan) : {map:?}"
    );
}

#[test]
fn a_second_trigger_during_the_launch_creates_no_duplicate() {
    let mut sim = Sim::new(config());
    let (_, out) = sim.start(MAIN);
    assert_eq!(out, vec![launch("map"), launch("voice")]);
    let (_, out) = sim.start(MAIN);
    assert!(
        out.is_empty(),
        "lancements en cours, pas encore détectés : aucun doublon"
    );
    sim.complete_launch("map", MAP);
    sim.complete_launch("voice", VOICE);
    assert!(sim.advance(60_000).is_empty());
}

#[test]
fn two_group_items_opened_together_launch_the_rest_once() {
    let cfg = Config {
        apps: vec![app("main", MAIN), app("map", MAP), app("voice", VOICE)],
        folders: vec![group_folder("g", &["main", "map", "voice"])],
        ..Config::default()
    };
    let mut sim = Sim::new(cfg);
    let (_, first) = sim.start(MAIN);
    let (_, second) = sim.start(MAP);
    assert_eq!(first, vec![launch("map"), launch("voice")]);
    assert!(second.is_empty(), "Voice est déjà en cours de lancement");
}

#[test]
fn same_file_name_elsewhere_is_another_program() {
    let mut sim = Sim::new(config());
    sim.start(OTHER_MAP);
    let (_, out) = sim.start(MAIN);
    assert_eq!(
        out,
        vec![launch("map"), launch("voice")],
        "détection par le chemin configuré, pas seulement par le nom"
    );
}

#[test]
fn opening_a_partly_open_folder_from_the_menu_starts_only_the_missing_apps() {
    let mut sim = Sim::new(config());
    sim.start(MAIN);
    sim.complete_launch("map", MAP);
    let voice = sim.complete_launch("voice", VOICE);
    sim.exit(voice);
    assert_eq!(sim.phase("f"), FolderPhase::Active);
    let out = sim.send(Event::OpenFolder(FolderId("f".into())));
    assert_eq!(
        out,
        vec![launch("voice")],
        "Main et Map tournent : seule Voice"
    );
}
