//! Rotation et bornage des fichiers de journal.

use std::fs;
use std::path::PathBuf;

use applinker_log::{FILES, FileLog, file_path};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("applinker-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn size(path: &std::path::Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

#[test]
fn nothing_is_created_before_the_first_line() {
    let tmp = TempDir::new("lazy");
    let _log = FileLog::new(tmp.0.clone(), 100);
    assert!(!tmp.0.exists());
}

#[test]
fn files_rotate_and_stay_bounded() {
    let tmp = TempDir::new("rotate");
    let log = FileLog::new(tmp.0.clone(), 100);
    let line = "x".repeat(29) + "\n"; // 30 octets : 3 lignes par fichier
    for _ in 0..40 {
        assert!(log.append(&line).is_ok());
    }
    for index in 0..FILES {
        let path = file_path(&tmp.0, index);
        assert!(path.exists(), "{path:?}");
        assert!(size(&path) <= 100, "{path:?} dépasse la limite");
    }
    assert!(
        !file_path(&tmp.0, FILES).exists(),
        "jamais plus de {FILES} fichiers"
    );
    assert_eq!(size(&file_path(&tmp.0, 1)), 90);
}

#[test]
fn existing_file_is_appended_and_counted() {
    let tmp = TempDir::new("reopen");
    {
        let log = FileLog::new(tmp.0.clone(), 100);
        assert!(log.append(&"a".repeat(80)).is_ok());
    }
    let log = FileLog::new(tmp.0.clone(), 100);
    assert!(log.append(&"b".repeat(30)).is_ok());
    assert_eq!(
        size(&file_path(&tmp.0, 0)),
        30,
        "la taille existante déclenche la rotation"
    );
    assert_eq!(size(&file_path(&tmp.0, 1)), 80);
}

#[test]
fn oversized_line_is_still_written() {
    let tmp = TempDir::new("big");
    let log = FileLog::new(tmp.0.clone(), 10);
    assert!(log.append(&"z".repeat(50)).is_ok());
    assert_eq!(size(&file_path(&tmp.0, 0)), 50);
}
