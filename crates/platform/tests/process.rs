//! Contrôleur de processus sur un vrai Windows (runner CI) : lancement, identité, fermeture.
#![cfg(windows)]

use applinker_core::LaunchTarget;
use applinker_core::engine::{ProcessInfo, ProcessKey};
use applinker_platform::{CloseRequest, LaunchError, launch, request_close, snapshot, terminate};

fn system32(exe: &str) -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{root}\System32\{exe}")
}

/// `cmd.exe` qui vit quelques secondes, sans fenêtre propre (console hébergée par conhost).
fn start_sleeper() -> ProcessInfo {
    let target = LaunchTarget::Exe {
        exe: system32("cmd.exe"),
        args: ["/c", "ping", "-n", "20", "127.0.0.1"]
            .map(String::from)
            .to_vec(),
        working_dir: None,
    };
    match launch(&target, true) {
        Ok(Some(info)) => info,
        other => panic!("lancement de cmd.exe : {other:?}"),
    }
}

#[test]
fn launched_process_has_a_full_identity_and_can_be_terminated() {
    let info = start_sleeper();
    assert!(
        info.image
            .to_ascii_lowercase()
            .ends_with(r"\system32\cmd.exe"),
        "{}",
        info.image
    );
    assert!(info.key.created > 0);

    let found = snapshot(|name| name.eq_ignore_ascii_case("cmd.exe")).unwrap_or_default();
    assert!(
        found.iter().any(|p| p.key == info.key),
        "présent dans l'instantané"
    );

    assert!(matches!(
        request_close(&info),
        Ok(CloseRequest::NoWindow | CloseRequest::Sent(_))
    ));
    assert!(matches!(terminate(&info), Ok(true)));
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(
        matches!(terminate(&info), Ok(false)),
        "déjà terminé : rien à faire"
    );
    assert!(matches!(request_close(&info), Ok(CloseRequest::Gone)));
}

#[test]
fn reused_pid_is_never_touched() {
    let info = start_sleeper();
    let impostor = ProcessInfo {
        key: ProcessKey {
            pid: info.key.pid,
            created: 1,
        },
        image: info.image.clone(),
    };
    assert!(matches!(request_close(&impostor), Ok(CloseRequest::Gone)));
    assert!(matches!(terminate(&impostor), Ok(false)));
    let other_image = ProcessInfo {
        image: system32("notepad.exe"),
        ..info.clone()
    };
    assert!(
        matches!(terminate(&other_image), Ok(false)),
        "chemin différent"
    );
    assert!(
        matches!(terminate(&info), Ok(true)),
        "le vrai est toujours là"
    );
}

#[test]
fn launch_errors_are_typed() {
    let missing = LaunchTarget::Exe {
        exe: r"C:\nope\absent.exe".into(),
        args: vec![],
        working_dir: None,
    };
    assert!(matches!(
        launch(&missing, false),
        Err(LaunchError::NotFound)
    ));
    let unsafe_uri = LaunchTarget::Uri {
        uri: r"file:///C:/Windows/System32/cmd.exe".into(),
    };
    assert!(matches!(
        launch(&unsafe_uri, false),
        Err(LaunchError::UnsafeUri)
    ));
    // Variable inconnue laissée telle quelle : jamais résolue depuis le dossier courant (#141).
    let unresolved = LaunchTarget::Exe {
        exe: r"%APPLINKER_ABSENT%\cmd.exe".into(),
        args: vec![],
        working_dir: None,
    };
    assert!(matches!(
        launch(&unresolved, false),
        Err(LaunchError::UnresolvedPath)
    ));
    let escaping = LaunchTarget::Aumid {
        aumid: r"..\..\Windows\System32\cmd.exe".into(),
    };
    assert!(matches!(
        launch(&escaping, false),
        Err(LaunchError::UnsafeUri)
    ));
}
