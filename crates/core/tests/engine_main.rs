//! Scénarios du mode App principale (`docs/spec.md` §7), horloge et processus simulés.

mod common;

use applinker_core::engine::{
    Command, Event, FolderPhase, MAX_ATTEMPTS, Notice, ProcessInfo, ProcessKey,
};
use applinker_core::{ClosePolicy, CloseScope, Config, LaunchTarget};
use common::{Sim, app, closed_keys, id, launch, main_folder};

const DOFUS: &str = r"C:\Games\Dofus\Dofus.exe";
const MAP: &str = r"C:\Tools\MapTraveller\MapTraveller.exe";
const DISCORD_UPDATE: &str = r"C:\Discord\Update.exe";
const DISCORD: &str = r"C:\Discord\app-1.0\Discord.exe";

fn dofus_config() -> Config {
    let mut discord = app("discord", DISCORD_UPDATE);
    discord.detect = vec!["Discord.exe".into()];
    discord.launch_delay_ms = 3_000;
    Config {
        apps: vec![app("dofus", DOFUS), app("map", MAP), discord],
        folders: vec![main_folder("f", "dofus", &["dofus", "map"])],
        ..Config::default()
    }
}

#[test]
fn s1_main_launches_linked_app_once() {
    let mut sim = Sim::new(dofus_config());
    let (_, out) = sim.start(DOFUS);
    assert_eq!(out, vec![launch("map")]);
    assert_eq!(sim.phase("f"), FolderPhase::Active);
    sim.complete_launch("map", MAP);
    assert!(sim.advance(60_000).is_empty(), "rien d'autre à faire");
}

#[test]
fn s2_s3_multi_account_closes_after_last_client() {
    let mut sim = Sim::new(dofus_config());
    let (c1, _) = sim.start(DOFUS);
    let map = sim.complete_launch("map", MAP);
    let (c2, out) = sim.start(DOFUS);
    assert!(out.is_empty(), "un second client ne relance rien");
    assert!(sim.exit(c1).is_empty());
    assert!(sim.advance(10_000).is_empty(), "un client tourne encore");
    assert!(sim.exit(c2).is_empty());
    assert_eq!(sim.phase("f"), FolderPhase::PendingClose);
    assert!(sim.advance(4_999).is_empty(), "délai de fermeture de 5 s");
    let out = sim.advance(1);
    assert_eq!(closed_keys(&out), vec![map]);
    assert_eq!(sim.phase("f"), FolderPhase::Closing);
    assert!(sim.exit(map).is_empty(), "pas de réaction en chaîne");
    assert_eq!(sim.phase("f"), FolderPhase::Idle);
}

#[test]
fn s4_reopening_during_delay_cancels_close() {
    let mut sim = Sim::new(dofus_config());
    let (c1, _) = sim.start(DOFUS);
    sim.complete_launch("map", MAP);
    sim.exit(c1);
    sim.advance(2_000);
    let (_, out) = sim.start(DOFUS);
    assert!(out.is_empty(), "ni fermeture ni relance");
    assert_eq!(sim.phase("f"), FolderPhase::Active);
    assert!(sim.advance(60_000).is_empty());
}

#[test]
fn reopening_during_closing_reactivates_the_folder_once_closed() {
    let mut sim = Sim::new(dofus_config());
    let (c1, _) = sim.start(DOFUS);
    let map = sim.complete_launch("map", MAP);
    sim.exit(c1);
    let out = sim.advance(5_000);
    assert_eq!(closed_keys(&out), vec![map]);
    assert_eq!(sim.phase("f"), FolderPhase::Closing);

    let (c2, out) = sim.start(DOFUS);
    assert!(out.is_empty(), "la fermeture demandée suit son cours");
    let out = sim.exit(map);
    assert_eq!(out, vec![launch("map")], "rouvert : l'app liée revient");
    assert_eq!(sim.phase("f"), FolderPhase::Active);
    let map = sim.complete_launch("map", MAP);

    sim.exit(c2);
    let out = sim.advance(5_000);
    assert_eq!(
        closed_keys(&out),
        vec![map],
        "et se referme avec la principale"
    );
}

#[test]
fn manual_close_with_the_users_main_still_open_does_not_reopen() {
    let mut sim = Sim::new(dofus_config());
    sim.start(DOFUS);
    let map = sim.complete_launch("map", MAP);
    let out = sim.send(Event::CloseFolder(applinker_core::FolderId("f".into())));
    assert_eq!(
        closed_keys(&out),
        vec![map],
        "Dofus, ouvert par l'utilisateur, reste"
    );
    assert!(
        sim.exit(map).is_empty(),
        "fermé à la main : pas de réouverture"
    );
    assert_eq!(sim.phase("f"), FolderPhase::Idle);
}

#[test]
fn s5_app_opened_by_user_is_left_alone() {
    let mut sim = Sim::new(dofus_config());
    let (_, out) = sim.start(MAP);
    assert!(
        out.is_empty(),
        "une app liée ne déclenche pas la principale"
    );
    let (dofus, out) = sim.start(DOFUS);
    assert!(out.is_empty(), "déjà ouverte : pas de doublon");
    sim.exit(dofus);
    assert!(
        sim.advance(60_000).is_empty(),
        "openedByAppLinker : rien à fermer"
    );
    assert_eq!(sim.phase("f"), FolderPhase::Idle);
}

#[test]
fn close_scope_all_also_closes_user_apps_without_force() {
    let mut config = dofus_config();
    config.apps[1].force_kill = true;
    config.folders[0].close_scope = Some(CloseScope::All);
    let mut sim = Sim::new(config);
    let (map, _) = sim.start(MAP);
    let (dofus, _) = sim.start(DOFUS);
    sim.exit(dofus);
    let out = sim.advance(5_000);
    assert!(
        matches!(&out[..], [Command::Close { force: false, process, .. }] if process.key == map),
        "app de l'utilisateur fermée proprement, jamais tuée : {out:?}"
    );
}

#[test]
fn force_kill_applies_to_apps_opened_by_app_linker() {
    let mut config = dofus_config();
    config.apps[1].force_kill = true;
    let mut sim = Sim::new(config);
    let (dofus, _) = sim.start(DOFUS);
    sim.complete_launch("map", MAP);
    sim.exit(dofus);
    let out = sim.advance(5_000);
    assert!(matches!(&out[..], [Command::Close { force: true, .. }]));
}

#[test]
fn closing_a_linked_app_never_touches_the_main_app() {
    let mut sim = Sim::new(dofus_config());
    sim.start(DOFUS);
    let map = sim.complete_launch("map", MAP);
    assert!(sim.exit(map).is_empty());
    assert_eq!(sim.phase("f"), FolderPhase::Active);
    assert!(sim.advance(60_000).is_empty(), "et elle n'est pas relancée");
}

#[test]
fn never_policy_opens_but_never_closes() {
    let mut config = dofus_config();
    config.folders[0].close_policy = Some(ClosePolicy::Never);
    let mut sim = Sim::new(config);
    let (dofus, _) = sim.start(DOFUS);
    sim.complete_launch("map", MAP);
    sim.exit(dofus);
    assert!(sim.advance(60_000).is_empty());
    assert_eq!(sim.phase("f"), FolderPhase::Idle);
}

#[test]
fn s12_failed_launch_is_retried_then_reported() {
    let mut config = dofus_config();
    config.folders[0].items.push(id("discord"));
    config.apps[2].launch_delay_ms = 0;
    let mut sim = Sim::new(config);
    let (_, out) = sim.start(DOFUS);
    assert_eq!(
        out,
        vec![launch("map"), launch("discord")],
        "ordre du dossier"
    );
    let mut launches = 1;
    loop {
        let out = sim.send(Event::LaunchFailed {
            app: id("map"),
            reason: "introuvable".into(),
        });
        if let [Command::Notify(Notice::LaunchFailed { app, .. })] = &out[..] {
            assert_eq!(app, &id("map"));
            break;
        }
        assert!(out.is_empty());
        let retry = sim.advance(10_000);
        assert_eq!(retry, vec![launch("map")]);
        launches += 1;
    }
    assert_eq!(launches, MAX_ATTEMPTS);
    assert!(
        sim.advance(60_000)
            .iter()
            .all(|c| !matches!(c, Command::Launch(a) if a == &id("map")))
    );
}

#[test]
fn s13_launcher_hands_off_within_grace_window() {
    let mut config = dofus_config();
    config.folders[0].items = vec![id("dofus"), id("discord")];
    let mut sim = Sim::new(config);
    let (dofus, out) = sim.start(DOFUS);
    assert!(out.is_empty(), "Discord a un délai de 3 s");
    assert_eq!(sim.advance(3_000), vec![launch("discord")]);
    sim.send(Event::Launched(id("discord")));
    let (_, out) = sim.start(DISCORD_UPDATE);
    assert!(out.is_empty(), "le launcher n'est pas suivi");
    sim.advance(10_000);
    let (discord, out) = sim.start(DISCORD);
    assert!(out.is_empty());
    sim.exit(dofus);
    assert_eq!(
        closed_keys(&sim.advance(5_000)),
        vec![discord],
        "Discord a bien été attribué à App Linker"
    );
}

#[test]
fn signature_missing_after_grace_is_reported_once() {
    let mut sim = Sim::new(dofus_config());
    sim.start(DOFUS);
    sim.send(Event::Launched(id("map")));
    let out = sim.advance(30_000);
    assert_eq!(
        out,
        vec![Command::Notify(Notice::NotDetected { app: id("map") })]
    );
    let (_, out) = sim.start(MAP);
    assert!(out.is_empty());
}

#[test]
fn s14_disabling_a_folder_closes_nothing() {
    let mut config = dofus_config();
    let mut sim = Sim::new(config.clone());
    let (dofus, _) = sim.start(DOFUS);
    sim.complete_launch("map", MAP);
    config.folders[0].enabled = false;
    assert!(sim.send(Event::ConfigChanged(config)).is_empty());
    assert_eq!(sim.phase("f"), FolderPhase::Idle);
    sim.exit(dofus);
    assert!(sim.advance(60_000).is_empty());
}

#[test]
fn s15_startup_reconciliation_neither_launches_nor_closes() {
    let mut sim = Sim::new(dofus_config());
    let dofus = ProcessKey { pid: 8, created: 1 };
    let map = ProcessKey { pid: 9, created: 1 };
    let processes = vec![
        ProcessInfo {
            key: dofus,
            image: DOFUS.into(),
        },
        ProcessInfo {
            key: map,
            image: MAP.into(),
        },
        ProcessInfo {
            key: ProcessKey {
                pid: 10,
                created: 1,
            },
            image: r"C:\Windows\explorer.exe".into(),
        },
    ];
    assert!(
        sim.send(Event::Reconcile {
            processes,
            startup: true
        })
        .is_empty()
    );
    assert_eq!(sim.phase("f"), FolderPhase::Active);
    sim.exit(dofus);
    assert!(
        sim.advance(60_000).is_empty(),
        "Map Traveller était là avant nous"
    );
}

#[test]
fn startup_reconciliation_can_launch_missing_items_on_request() {
    let mut config = dofus_config();
    config.settings.launch_on_startup_reconcile = true;
    let mut sim = Sim::new(config);
    let processes = vec![ProcessInfo {
        key: ProcessKey { pid: 8, created: 1 },
        image: DOFUS.into(),
    }];
    let out = sim.send(Event::Reconcile {
        processes: processes.clone(),
        startup: true,
    });
    assert_eq!(out, vec![launch("map")]);
    let mut sim = Sim::new(dofus_config());
    sim.engine.handle(Event::Pause, 0);
    sim.send(Event::Resume);
    assert!(
        sim.send(Event::Reconcile {
            processes,
            startup: false
        })
        .is_empty(),
        "jamais hors démarrage"
    );
}

#[test]
fn linked_app_shared_with_another_active_folder_is_kept() {
    let mut config = dofus_config();
    config.apps.push(app("other", r"C:\Other\Other.exe"));
    config
        .folders
        .push(main_folder("g", "other", &["other", "map"]));
    let mut sim = Sim::new(config);
    let (dofus, _) = sim.start(DOFUS);
    let map = sim.complete_launch("map", MAP);
    let (other, out) = sim.start(r"C:\Other\Other.exe");
    assert!(out.is_empty(), "Map Traveller tourne déjà");
    sim.exit(dofus);
    assert!(
        sim.advance(60_000).is_empty(),
        "encore requise par le dossier g"
    );
    sim.exit(other);
    assert_eq!(closed_keys(&sim.advance(5_000)), vec![map]);
}

#[test]
fn pause_ignores_events_and_resume_never_launches() {
    let mut sim = Sim::new(dofus_config());
    sim.send(Event::Pause);
    assert!(sim.engine.is_paused());
    let (_, out) = sim.start(DOFUS);
    assert!(out.is_empty());
    assert!(sim.send(Event::Resume).is_empty());
    assert_eq!(
        sim.phase("f"),
        FolderPhase::Active,
        "rattrapé sans lancement"
    );
}

#[test]
fn delayed_launch_is_cancelled_when_main_quits_first() {
    let mut config = dofus_config();
    config.folders[0].items = vec![id("dofus"), id("discord")];
    let mut sim = Sim::new(config);
    let (dofus, _) = sim.start(DOFUS);
    sim.exit(dofus);
    assert!(
        sim.advance(60_000).is_empty(),
        "Discord n'est pas lancé après coup"
    );
}

#[test]
fn stubborn_app_does_not_block_the_folder_forever() {
    let mut sim = Sim::new(dofus_config());
    let (dofus, _) = sim.start(DOFUS);
    sim.complete_launch("map", MAP);
    sim.exit(dofus);
    sim.advance(5_000);
    assert_eq!(sim.phase("f"), FolderPhase::Closing);
    sim.advance(60_000);
    assert_eq!(sim.phase("f"), FolderPhase::Idle);
    let (_, out) = sim.start(DOFUS);
    assert!(
        out.is_empty(),
        "Map Traveller tourne encore : pas de doublon"
    );
}

// Cas du skill `app-compat` non couverts ci-dessus.

#[test]
fn protocol_launch_is_attributed_when_the_game_appears_late() {
    let mut config = dofus_config();
    config.apps[1].launch = LaunchTarget::Uri {
        uri: "steam://rungameid/1".into(),
    };
    config.apps[1].detect = vec!["MapTraveller.exe".into()];
    let mut sim = Sim::new(config);
    let (dofus, _) = sim.start(DOFUS);
    sim.send(Event::Launched(id("map")));
    let (_, out) = sim.start(r"C:\Steam\steam.exe");
    assert!(out.is_empty(), "le client du protocole n'est pas l'app");
    assert!(
        sim.advance(25_000).is_empty(),
        "démarrage lent, dans la grâce"
    );
    let (game, out) = sim.start(MAP);
    assert!(out.is_empty());
    sim.exit(dofus);
    assert_eq!(closed_keys(&sim.advance(5_000)), vec![game]);
}

#[test]
fn versioned_folder_is_followed_by_image_name() {
    let mut config = dofus_config();
    config.apps[1] = app("map", r"C:\Tools\Map\app-1.2\Map.exe");
    config.apps[1].match_by_name = true;
    let mut sim = Sim::new(config);
    let (dofus, _) = sim.start(DOFUS);
    let updated = sim.complete_launch("map", r"C:\Tools\Map\app-1.3\Map.exe");
    sim.exit(dofus);
    assert_eq!(closed_keys(&sim.advance(5_000)), vec![updated]);
}

#[test]
fn elevation_is_never_requested_and_the_reason_is_reported() {
    let mut sim = Sim::new(dofus_config());
    sim.start(DOFUS);
    let reason = "droits d'administrateur requis".to_owned();
    let mut last = Vec::new();
    for _ in 0..MAX_ATTEMPTS {
        last = sim.send(Event::LaunchFailed {
            app: id("map"),
            reason: reason.clone(),
        });
        sim.advance(10_000);
    }
    assert_eq!(
        last,
        vec![Command::Notify(Notice::LaunchFailed {
            app: id("map"),
            reason
        })]
    );
}

#[test]
fn an_app_opened_by_app_linker_is_stopped_if_it_does_not_close_by_default() {
    let mut sim = Sim::new(dofus_config());
    let (dofus, _) = sim.start(DOFUS);
    sim.complete_launch("map", MAP);
    sim.exit(dofus);
    let out = sim.advance(5_000);
    assert!(
        matches!(&out[..], [Command::Close { force: true, .. }]),
        "fermer le dossier ferme l'app, même réduite dans la zone de notification : {out:?}"
    );
}

#[test]
fn tray_app_without_force_kill_is_only_asked_to_close() {
    let mut config = dofus_config();
    for app in &mut config.apps {
        app.force_kill = false;
    }
    let mut sim = Sim::new(config);
    let (dofus, _) = sim.start(DOFUS);
    sim.complete_launch("map", MAP);
    sim.exit(dofus);
    let out = sim.advance(5_000);
    assert!(
        matches!(&out[..], [Command::Close { force: false, .. }]),
        "arrêt forcé seulement si l'app l'autorise : {out:?}"
    );
}

#[test]
fn folders_sharing_a_main_app_launch_each_item_once() {
    let mut config = dofus_config();
    config.apps[2].launch_delay_ms = 0;
    config
        .folders
        .push(main_folder("g", "dofus", &["dofus", "discord", "map"]));
    let mut sim = Sim::new(config);
    let (dofus, out) = sim.start(DOFUS);
    assert_eq!(out, vec![launch("map"), launch("discord")]);
    let map = sim.complete_launch("map", MAP);
    let discord = sim.complete_launch("discord", DISCORD);
    sim.exit(dofus);
    let mut closed = closed_keys(&sim.advance(5_000));
    closed.sort();
    assert_eq!(closed, vec![map, discord], "chaque app fermée une fois");
    assert_eq!(
        (sim.phase("f"), sim.phase("g")),
        (FolderPhase::Idle, FolderPhase::Closing),
        "f passe en premier et laisse ses apps à g, encore en attente"
    );
    sim.exit(map);
    sim.exit(discord);
    assert_eq!(
        (sim.phase("f"), sim.phase("g")),
        (FolderPhase::Idle, FolderPhase::Idle)
    );
}

#[test]
fn wake_up_reconciliation_neither_closes_nor_relaunches() {
    // Veille ou session verrouillée : la principale s'est fermée sans que sa fin soit vue.
    // Spec §6 : la réconciliation ne ferme rien d'elle-même ; le dossier redevient inactif.
    let mut sim = Sim::new(dofus_config());
    sim.start(DOFUS);
    let map = sim.complete_launch("map", MAP);
    let processes = vec![ProcessInfo {
        key: map,
        image: MAP.into(),
    }];
    let out = sim.send(Event::Reconcile {
        processes,
        startup: false,
    });
    assert!(out.is_empty(), "{out:?}");
    assert!(sim.advance(60_000).is_empty());
    assert_eq!(sim.phase("f"), FolderPhase::Idle);
}

#[test]
fn wake_up_reconciliation_keeps_a_folder_still_in_use() {
    let mut sim = Sim::new(dofus_config());
    let (dofus, _) = sim.start(DOFUS);
    let map = sim.complete_launch("map", MAP);
    let processes = [(dofus, DOFUS), (map, MAP)]
        .map(|(key, image)| ProcessInfo {
            key,
            image: image.into(),
        })
        .to_vec();
    let out = sim.send(Event::Reconcile {
        processes,
        startup: false,
    });
    assert!(out.is_empty());
    assert!(
        sim.advance(60_000).is_empty(),
        "rien ne change pendant l'usage"
    );
    assert_eq!(sim.phase("f"), FolderPhase::Active);
}
