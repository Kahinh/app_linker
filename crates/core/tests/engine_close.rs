//! Options de fermeture (#67) : chaque combinaison mode × `closePolicy` × `closeScope`.
//!
//! Dossier {A, B, C}, toutes les apps avec `forceKill`. Mode Principal (A) : l'utilisateur ouvre
//! B puis A, App Linker lance C ; l'utilisateur ferme A. Mode Groupe : l'utilisateur ouvre A,
//! App Linker lance B et C ; l'utilisateur ferme C.

mod common;

use applinker_core::engine::{Command, FolderPhase};
use applinker_core::{ClosePolicy, CloseScope, Config, Folder, Mode};
use common::{Sim, app, group_folder, main_folder};

const A: &str = r"C:\Apps\A.exe";
const B: &str = r"C:\Apps\B.exe";
const C: &str = r"C:\Apps\C.exe";

/// Fermetures attendues : (image, arrêt forcé autorisé).
type Closes = Vec<(&'static str, bool)>;

fn config(mode: Mode, policy: ClosePolicy, scope: CloseScope) -> Config {
    let mut folder: Folder = match mode {
        Mode::Main => main_folder("f", "a", &["a", "b", "c"]),
        Mode::Group => group_folder("f", &["a", "b", "c"]),
    };
    folder.close_policy = Some(policy);
    folder.close_scope = Some(scope);
    let mut apps = vec![app("a", A), app("b", B), app("c", C)];
    for a in &mut apps {
        a.force_kill = true;
    }
    Config {
        apps,
        folders: vec![folder],
        ..Config::default()
    }
}

/// Joue le scénario et renvoie les fermetures demandées : (image, arrêt forcé autorisé).
fn closes(mode: Mode, policy: ClosePolicy, scope: CloseScope) -> Closes {
    let mut sim = Sim::new(config(mode, policy, scope));
    let closed = match mode {
        Mode::Main => {
            sim.start(B);
            let (a, _) = sim.start(A);
            sim.complete_launch("c", C);
            a
        }
        Mode::Group => {
            sim.start(A);
            sim.complete_launch("b", B);
            sim.complete_launch("c", C)
        }
    };
    sim.exit(closed);
    let out = sim.advance(60_000);
    let mut result: Closes = out
        .iter()
        .filter_map(|c| match c {
            Command::Close { process, force, .. } => [A, B, C]
                .into_iter()
                .find(|i| *i == process.image)
                .map(|i| (i, *force)),
            _ => None,
        })
        .collect();
    result.sort();
    if result.is_empty() {
        assert_ne!(sim.phase("f"), FolderPhase::Closing);
    }
    result
}

#[test]
fn every_combination_of_mode_policy_and_scope() {
    use ClosePolicy::{AnyApp, LastTrigger, Never, WithMain};
    use CloseScope::{All, OpenedByAppLinker as Ours};
    let cases: [(Mode, ClosePolicy, CloseScope, Closes); 10] = [
        // Principal : fermer A ferme C ; B (ouverte par l'utilisateur) seulement avec `all`, sans forcer.
        (Mode::Main, WithMain, Ours, vec![(C, true)]),
        (Mode::Main, WithMain, All, vec![(B, false), (C, true)]),
        (Mode::Main, Never, Ours, vec![]),
        (Mode::Main, Never, All, vec![]),
        // Groupe : fermer C (lancée par App Linker).
        (Mode::Group, AnyApp, Ours, vec![(B, true)]),
        (Mode::Group, AnyApp, All, vec![(A, false), (B, true)]),
        (Mode::Group, LastTrigger, Ours, vec![]),
        (Mode::Group, LastTrigger, All, vec![]),
        (Mode::Group, Never, Ours, vec![]),
        (Mode::Group, Never, All, vec![]),
    ];
    for (mode, policy, scope, expected) in cases {
        assert_eq!(
            closes(mode, policy, scope),
            expected,
            "{mode:?} × {policy:?} × {scope:?}"
        );
    }
}

#[test]
fn last_trigger_closes_when_the_user_has_closed_their_apps() {
    let mut sim = Sim::new(config(
        Mode::Group,
        ClosePolicy::LastTrigger,
        CloseScope::OpenedByAppLinker,
    ));
    let (a, _) = sim.start(A);
    let b = sim.complete_launch("b", B);
    let c = sim.complete_launch("c", C);
    sim.exit(a);
    let mut closed = common::closed_keys(&sim.advance(5_000));
    closed.sort();
    assert_eq!(closed, vec![b, c]);
}
