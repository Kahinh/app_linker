//! Catalogue des apps du sélecteur (#68) sur un vrai Windows : liste non vide, cibles cohérentes,
//! icônes PNG valides. Affiche les durées pour suivre le coût de l'ouverture du sélecteur.
#![cfg(windows)]

use std::time::Instant;

use applinker_core::LaunchTarget;
use applinker_platform::{describe_file, icon_png, installed_apps, running_apps};

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

#[test]
fn installed_apps_have_names_targets_and_icons() {
    let start = Instant::now();
    let Ok(apps) = installed_apps() else {
        panic!("dossier des applications inaccessible");
    };
    println!("{} apps installées en {:?}", apps.len(), start.elapsed());
    assert!(!apps.is_empty(), "aucune app installée trouvée");
    for app in &apps {
        assert!(!app.name.is_empty());
        match &app.target {
            LaunchTarget::Exe { exe, .. } => assert!(exe.to_lowercase().ends_with(".exe"), "{exe}"),
            LaunchTarget::Aumid { aumid } => {
                assert!(aumid.contains('!'), "{aumid}");
                assert!(
                    !app.detect.is_empty(),
                    "{aumid} sans processus à surveiller"
                );
            }
            other => panic!("cible inattendue : {other:?}"),
        }
    }
    let start = Instant::now();
    let icons = apps
        .iter()
        .take(20)
        .filter_map(|app| icon_png(&app.parsing_name, 32).ok())
        .collect::<Vec<_>>();
    println!("{} icônes en {:?}", icons.len(), start.elapsed());
    assert!(!icons.is_empty());
    assert!(icons.iter().all(|png| png.starts_with(&PNG_SIGNATURE)));
}

#[test]
fn file_is_described_by_its_version_info() {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let Ok(entry) = describe_file(&format!(r"{windir}\System32\notepad.exe")) else {
        panic!("notepad introuvable");
    };
    assert!(!entry.name.is_empty());
    assert!(icon_png(&entry.parsing_name, 32).is_ok_and(|png| png.starts_with(&PNG_SIGNATURE)));
}

#[test]
fn running_apps_are_listed_without_error() {
    let start = Instant::now();
    let apps = running_apps();
    println!("{} apps ouvertes en {:?}", apps.len(), start.elapsed());
}
