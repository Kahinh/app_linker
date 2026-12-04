use super::*;

fn exe(name: &str, path: &str) -> Entry {
    Entry {
        name: name.into(),
        publisher: String::new(),
        source: Source::Desktop,
        target: LaunchTarget::Exe {
            exe: path.into(),
            args: Vec::new(),
            working_dir: None,
        },
        detect: Vec::new(),
        parsing_name: path.into(),
    }
}

#[test]
fn uninstallers_help_and_documents_are_dropped() {
    let kept = curate(vec![
        exe("Uninstall OBS", r"C:\obs\uninstall.exe"),
        exe("OBS Studio", r"C:\obs\obs64.exe"),
        exe("Désinstaller Foo", r"C:\foo\unins000.exe"),
        exe("Foo Help", r"C:\foo\help.chm"),
        exe("Foo website", r"C:\foo\site.url"),
        exe("Bar", r"C:\bar\unins001.exe"),
        exe("Baz notes", r"C:\baz\notes.txt"),
    ]);
    let names: Vec<_> = kept.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["OBS Studio"]);
}

#[test]
fn duplicates_by_target_keep_the_first_and_sort_by_name() {
    let mut store = exe("Spotify", "");
    store.source = Source::Store;
    store.target = LaunchTarget::Aumid {
        aumid: "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into(),
    };
    let kept = curate(vec![
        exe("discord", r"C:\D\Update.exe"),
        exe("Visual Studio Code", r"C:\Code\Code.exe"),
        exe("Code", r"c:\code\code.EXE"),
        store.clone(),
        store,
    ]);
    let names: Vec<_> = kept.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["discord", "Spotify", "Visual Studio Code"]);
}

#[test]
fn same_exe_with_other_arguments_is_another_app() {
    let mut profile = exe("Firefox (travail)", r"C:\Firefox\firefox.exe");
    if let LaunchTarget::Exe { args, .. } = &mut profile.target {
        args.push("-P travail".into());
    }
    let kept = curate(vec![exe("Firefox", r"C:\Firefox\firefox.exe"), profile]);
    assert_eq!(kept.len(), 2);
}

#[test]
fn store_executable_is_read_from_the_manifest() {
    let manifest = r#"<Package><Applications>
        <Application Id="Other" Executable="other.exe" EntryPoint="x"/>
        <Application Id="Spotify" Executable="Spotify.exe" EntryPoint="Windows.FullTrustApplication">
        </Application></Applications></Package>"#;
    assert_eq!(
        manifest_executable(manifest, "Spotify").as_deref(),
        Some("Spotify.exe")
    );
    assert_eq!(
        manifest_executable(manifest, "Other").as_deref(),
        Some("other.exe")
    );
    let nested = r#"<Application Id="App" Executable="VFS\ProgramFilesX64\App\app.exe">"#;
    assert_eq!(
        manifest_executable(nested, "App").as_deref(),
        Some("app.exe")
    );
    let hosted = r#"<Application Id="App" StartPage="index.html">"#;
    assert_eq!(manifest_executable(hosted, "App"), None);
    assert_eq!(manifest_executable(manifest, "Missing"), None);
}

#[test]
fn internet_shortcuts_give_their_app_address() {
    let steam = "[{000214A0-0000-0000-C000-000000000046}]\r\nProp3=19,0\r\n[InternetShortcut]\r\nIDList=\r\nIconIndex=0\r\nURL=steam://rungameid/440\r\nIconFile=C:\\Steam\\tf.ico\r\n";
    assert_eq!(
        internet_shortcut(steam).as_deref(),
        Some("steam://rungameid/440")
    );
    assert_eq!(
        internet_shortcut("[internetshortcut]\nurl = discord://"),
        Some("discord://".into())
    );
}

#[test]
fn web_pages_and_unsafe_addresses_are_not_apps() {
    assert_eq!(
        internet_shortcut("[InternetShortcut]\nURL=https://example.com"),
        None
    );
    assert_eq!(
        internet_shortcut("[InternetShortcut]\nURL=file:///C:/evil.exe"),
        None
    );
    assert_eq!(
        internet_shortcut("[Other]\nURL=steam://rungameid/440"),
        None
    );
    assert_eq!(internet_shortcut(""), None);
}
