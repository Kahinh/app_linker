#![allow(clippy::unwrap_used, clippy::expect_used)]
use applinker_core::{
    AppId, ClosePolicy, CloseScope, Config, FolderId, LaunchTarget, Mode, ValidationError,
};

const SPEC_EXAMPLE: &str = r#"{
  "schemaVersion": 1,
  "settings": { "startWithWindows": true, "closeDelayMs": 5000, "language": "system" },
  "apps": [
    { "id": "dofus", "name": "Dofus", "launch": { "exe": "C:\\Users\\me\\AppData\\Local\\Ankama\\Dofus\\Dofus.exe" } },
    { "id": "maptraveller", "name": "Map Traveller", "launch": { "exe": "C:\\Tools\\MapTraveller\\MapTraveller.exe" },
      "detect": ["MapTraveller.exe"], "startMinimized": false },
    { "id": "discord", "name": "Discord",
      "launch": { "exe": "C:\\Users\\me\\AppData\\Local\\Discord\\Update.exe", "args": ["--processStart", "Discord.exe"] },
      "detect": ["Discord.exe"], "startMinimized": true, "launchDelayMs": 3000 },
    { "id": "spotify", "name": "Spotify", "launch": { "aumid": "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify" },
      "detect": ["Spotify.exe"] },
    { "id": "game", "name": "Jeu", "launch": { "uri": "steam://rungameid/42" }, "detect": ["game.exe"] }
  ],
  "folders": [
    { "id": "f-dofus", "name": "Dofus", "mode": "main", "mainApp": "dofus",
      "items": ["dofus", "maptraveller", "discord"], "closePolicy": "withMain" },
    { "id": "f-stream", "name": "Stream", "mode": "group", "items": ["spotify", "game"] }
  ]
}"#;

fn spec_config() -> Config {
    serde_json::from_str(SPEC_EXAMPLE).expect("l'exemple de la spec doit être valide")
}

#[test]
fn spec_example_parses_and_validates() {
    let c = spec_config();
    assert_eq!(c.apps.len(), 5);
    assert_eq!(c.validate(), Ok(()));
    let discord = c.app(&AppId("discord".into())).unwrap();
    assert!(discord.start_minimized);
    assert_eq!(discord.launch_delay_ms, 3000);
    assert_eq!(discord.grace_ms, 30_000, "fenêtre de grâce par défaut");
    assert!(matches!(&discord.launch, LaunchTarget::Exe { args, .. } if args.len() == 2));
    assert!(matches!(c.apps[3].launch, LaunchTarget::Aumid { .. }));
    assert!(matches!(c.apps[4].launch, LaunchTarget::Uri { .. }));
}

#[test]
fn round_trip_is_stable() {
    let c = spec_config();
    let json = serde_json::to_string(&c).unwrap();
    let back: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(c, back);
    assert!(
        !json.contains("forceKill"),
        "les valeurs par défaut ne sont pas écrites"
    );
}

#[test]
fn close_defaults_depend_on_mode() {
    let c = spec_config();
    let main = &c.folders[0];
    assert_eq!(main.effective_close_policy(), ClosePolicy::WithMain);
    assert_eq!(main.effective_close_scope(), CloseScope::OpenedByAppLinker);
    let group = &c.folders[1];
    assert_eq!(group.mode, Mode::Group);
    assert_eq!(group.effective_close_policy(), ClosePolicy::AnyApp);
    assert_eq!(
        group.effective_close_scope(),
        CloseScope::All,
        "« fermer une app ferme tout le groupe » ferme tout"
    );
    assert_eq!(group.effective_close_delay_ms(&c.settings), 5000);
}

#[test]
fn validation_reports_every_problem() {
    let mut c = spec_config();
    c.apps[1].launch = LaunchTarget::Exe {
        exe: "MapTraveller.exe".into(),
        args: vec![],
        working_dir: None,
    };
    c.apps.push(c.apps[0].clone());
    let f = &mut c.folders[0];
    f.items.push(AppId("ghost".into()));
    f.close_policy = Some(ClosePolicy::AnyApp);
    c.folders[1].main_app = Some(AppId("spotify".into()));
    c.folders[1].items.truncate(1);

    let errors = c.validate().unwrap_err();
    let f0 = FolderId("f-dofus".into());
    let f1 = FolderId("f-stream".into());
    for expected in [
        ValidationError::RelativeExePath(AppId("maptraveller".into())),
        ValidationError::DuplicateApp(AppId("dofus".into())),
        ValidationError::UnknownItem {
            folder: f0.clone(),
            app: AppId("ghost".into()),
        },
        ValidationError::PolicyDoesNotFitMode(f0),
        ValidationError::MainAppInGroup(f1.clone()),
        ValidationError::TooFewItems(f1),
    ] {
        assert!(
            errors.contains(&expected),
            "erreur attendue absente : {expected}\n{errors:?}"
        );
    }
}

#[test]
fn main_mode_requires_main_app_in_items() {
    let mut c = spec_config();
    c.folders[0].main_app = None;
    assert!(
        c.validate()
            .unwrap_err()
            .contains(&ValidationError::MissingMainApp(FolderId("f-dofus".into())))
    );
    c.folders[0].main_app = Some(AppId("spotify".into()));
    assert!(
        c.validate()
            .unwrap_err()
            .contains(&ValidationError::MainAppNotInItems(FolderId(
                "f-dofus".into()
            )))
    );
}

#[test]
fn absolute_paths() {
    use applinker_core::validate::is_absolute_windows_path as abs;
    assert!(abs(r"C:\a.exe"));
    assert!(abs("d:/a.exe"));
    assert!(abs(r"\\srv\share\a.exe"));
    assert!(abs(r"%LOCALAPPDATA%\Discord\Update.exe"));
    assert!(!abs("a.exe"));
    assert!(!abs(r"..\a.exe"));
    assert!(!abs("%oops"));
}

#[test]
fn paths_are_rooted_once_expanded() {
    use applinker_core::validate::is_rooted_windows_path as rooted;
    assert!(rooted(r"C:\a.exe"));
    assert!(rooted(r"\\srv\share\a.exe"));
    assert!(
        !rooted(r"%OOPS%\a.exe"),
        "variable inconnue, non développée"
    );
    assert!(!rooted(r"a\b.exe"));
}

#[test]
fn store_ids_cannot_leave_the_apps_folder() {
    use applinker_core::validate::is_valid_aumid as ok;
    assert!(ok("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"));
    assert!(ok("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"));
    assert!(!ok(r"..\..\Windows\System32\cmd.exe"));
    assert!(!ok("A..B!App"));
    assert!(!ok("Famille!App /c calc"));
    assert!(!ok(""));
}

#[test]
fn launch_targets_are_checked() {
    let mut c = spec_config();
    let id = c.apps[0].id.clone();
    c.apps[0].launch = LaunchTarget::Exe {
        exe: r"C:\Outils\lancer.CMD".into(),
        args: vec!["&calc".into()],
        working_dir: None,
    };
    assert!(
        c.validate()
            .unwrap_err()
            .contains(&ValidationError::ScriptWithArguments(id.clone()))
    );
    c.apps[0].launch = LaunchTarget::Exe {
        exe: r"C:\Outils\lancer.cmd".into(),
        args: vec![],
        working_dir: Some(r"Outils".into()),
    };
    assert!(
        c.validate()
            .unwrap_err()
            .contains(&ValidationError::RelativeWorkingDir(id.clone()))
    );
    c.apps[0].launch = LaunchTarget::Aumid {
        aumid: "x/../y".into(),
    };
    assert!(
        c.validate()
            .unwrap_err()
            .contains(&ValidationError::InvalidAumid(id))
    );
}

#[test]
fn uris_are_restricted() {
    use applinker_core::validate::is_allowed_uri;
    assert!(is_allowed_uri("steam://rungameid/440"));
    assert!(is_allowed_uri("discord://"));
    assert!(
        !is_allowed_uri(r"C:\evil.exe"),
        "une lettre de lecteur n'est pas un schéma"
    );
    assert!(!is_allowed_uri("file:///C:/evil.exe"));
    assert!(!is_allowed_uri("JavaScript:alert(1)"));
    assert!(!is_allowed_uri("pas d'adresse"));
    for detourable in [
        "ms-msdt:/id PCWDiagnostic",
        "MS-AppInstaller:?source=http://x/a.appx",
        "ms-officecmd:{}",
        r"search-ms:query=x&crumb=location:\\attaquant\partage",
        "shell:startup",
        "hcp://system",
        "its:x.chm::/a.htm",
    ] {
        assert!(!is_allowed_uri(detourable), "{detourable}");
    }
    assert!(is_allowed_uri("ms-settings:sound"));
    assert!(is_allowed_uri(
        "ms-windows-store://pdp/?productid=9NBLGGH4NNS1"
    ));
}

#[test]
fn shell_launched_apps_need_a_detection_signature() {
    let mut c = spec_config();
    c.apps[3].detect.clear();
    assert_eq!(
        c.validate(),
        Err(vec![ValidationError::MissingDetection(AppId(
            "spotify".into()
        ))])
    );
}

#[test]
fn an_app_is_defined_once_and_shared_by_folders() {
    let mut c = spec_config();
    let mut shared = c.folders[1].clone();
    shared.id = FolderId("f-shared".into());
    shared.items = vec![AppId("discord".into()), AppId("game".into())];
    c.folders.push(shared);
    assert_eq!(c.validate(), Ok(()), "relation N-N entre apps et dossiers");

    let mut twin = c.apps[0].clone();
    twin.id = AppId("dofus-2".into());
    if let LaunchTarget::Exe { exe, .. } = &mut twin.launch {
        *exe = exe.to_uppercase();
    }
    c.apps.push(twin.clone());
    assert_eq!(
        c.validate(),
        Err(vec![ValidationError::DuplicateTarget {
            first: AppId("dofus".into()),
            second: AppId("dofus-2".into()),
        }])
    );
    if let LaunchTarget::Exe { args, .. } = &mut twin.launch {
        args.push("--account=2".into());
    }
    *c.apps.last_mut().unwrap() = twin;
    assert_eq!(c.validate(), Ok(()), "arguments différents : deux apps");
}

#[test]
fn auto_launch_is_on_by_default_and_written_only_when_off() {
    let mut c = spec_config();
    assert!(
        c.folders.iter().all(|f| f.auto_launch),
        "absent : lancement auto"
    );
    assert!(!serde_json::to_string(&c).unwrap().contains("autoLaunch"));
    c.folders[0].auto_launch = false;
    let json = serde_json::to_string(&c).unwrap();
    assert!(json.contains(r#""autoLaunch":false"#));
    let back: Config = serde_json::from_str(&json).unwrap();
    assert!(!back.folders[0].auto_launch);
}
