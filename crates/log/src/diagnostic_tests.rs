#![allow(clippy::unwrap_used)]

use super::*;

fn masks() -> Masks {
    Masks::from_env(|name| match name {
        "USERPROFILE" => Some(r"C:\Users\Adrien".to_owned()),
        "USERNAME" => Some("Adrien".to_owned()),
        _ => None,
    })
}

#[test]
fn personal_paths_are_masked_in_every_spelling() {
    let masks = masks();
    assert_eq!(
        masks.apply(r"lancement de C:\Users\adrien\Games\x.exe"),
        r"lancement de %USERPROFILE%\Games\x.exe"
    );
    assert_eq!(
        masks.apply(r#"{"exe": "C:\\Users\\Adrien\\AppData\\x.exe"}"#),
        r#"{"exe": "%USERPROFILE%\\AppData\\x.exe"}"#
    );
    assert_eq!(
        masks.apply("file:///C:/Users/Adrien/x"),
        "file:///%USERPROFILE%/x"
    );
    assert_eq!(
        masks.apply(r"D:\Adrien\Jeux\a.exe et Adrien seul"),
        r"D:\%USERNAME%\Jeux\a.exe et Adrien seul",
        "le nom seul n'est masqué que dans un chemin"
    );
    assert_eq!(
        Masks::default().apply(r"C:\Users\Adrien"),
        r"C:\Users\Adrien"
    );
}

#[test]
fn masking_keeps_non_ascii_text_intact() {
    let masks = masks();
    assert_eq!(
        masks.apply(r"« Été » C:\USERS\ADRIEN\é"),
        r"« Été » %USERPROFILE%\é"
    );
}

#[test]
fn crc32_matches_the_reference_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32(b""), 0);
}

#[test]
fn zip_has_entries_then_central_directory() {
    let entries = vec![
        ("system.txt".to_owned(), b"Windows".to_vec()),
        ("logs/é.log".to_owned(), b"ligne\r\n".to_vec()),
    ];
    let archive = zip(&entries);
    assert_eq!(&archive[..4], b"PK\x03\x04");
    let end = archive.len() - 22;
    assert_eq!(&archive[end..end + 4], b"PK\x05\x06");
    assert_eq!(
        u16::from_le_bytes([archive[end + 10], archive[end + 11]]),
        2
    );
    let start = u32::from_le_bytes(archive[end + 16..end + 20].try_into().unwrap()) as usize;
    assert_eq!(&archive[start..start + 4], b"PK\x01\x02");
    // Contenu stocké tel quel, juste après l'en-tête local (30 octets) et le nom.
    assert_eq!(&archive[30 + 10..30 + 10 + 7], b"Windows");
    let crc = u32::from_le_bytes(archive[14..18].try_into().unwrap());
    assert_eq!(crc, crc32(b"Windows"));
}

struct TempDir(std::path::PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("applinker-diag-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("logs").join("ui")).unwrap();
        Self(dir)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn collect_takes_config_logs_and_crash_reports_masked() {
    let t = TempDir::new("collect");
    let logs = t.0.join("logs");
    fs::write(
        t.0.join("config.json"),
        r#"{"exe": "C:\\Users\\Adrien\\a.exe"}"#,
    )
    .unwrap();
    fs::write(file_path(&logs, 0), "résident\r\n").unwrap();
    fs::write(file_path(&logs, 1), "ancien\r\n").unwrap();
    fs::write(file_path(&logs.join("ui"), 0), r"ui C:\Users\Adrien").unwrap();
    crash::write(&logs, "2026-12-04T10:00:00.000Z", "panique").unwrap();

    let sources = Sources {
        config_dir: Some(&t.0),
        logs_dir: Some(&logs),
        redact_config: None,
    };
    let entries = collect(&sources, "Windows build 26100", &masks());
    let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "system.txt",
            "config.json",
            "logs/applinker.log",
            "logs/applinker.1.log",
            "logs/crash-2026-12-04T10-00-00Z.txt",
            "logs/ui/applinker.log",
        ]
    );
    let text = |name: &str| {
        let (_, bytes) = entries.iter().find(|(n, _)| n == name).unwrap();
        String::from_utf8(bytes.clone()).unwrap()
    };
    assert_eq!(text("config.json"), r#"{"exe": "%USERPROFILE%\\a.exe"}"#);
    assert_eq!(text("logs/ui/applinker.log"), "ui %USERPROFILE%");
}

#[test]
fn configuration_is_redacted_when_asked_and_withheld_when_unreadable() {
    let t = TempDir::new("redact");
    fs::write(t.0.join("config.json"), "args: --token=secret").unwrap();
    fs::write(t.0.join("config.json.bak"), "garder").unwrap();
    let sources = Sources {
        config_dir: Some(&t.0),
        logs_dir: None,
        redact_config: Some(|text| (text != "args: --token=secret").then(|| format!("[{text}]"))),
    };
    let entries = collect(&sources, "", &Masks::default());
    let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        ["system.txt", "config.json.masqué.txt", "config.json.bak"]
    );
    assert!(
        !entries
            .iter()
            .any(|(_, b)| String::from_utf8_lossy(b).contains("secret"))
    );
    assert_eq!(entries[2].1, b"[garder]");
}
