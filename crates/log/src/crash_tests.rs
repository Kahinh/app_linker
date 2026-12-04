#![allow(clippy::unwrap_used)]

use super::*;

struct TempDir(PathBuf);
impl TempDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("applinker-crash-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn report_says_what_where_and_what_happened_before() {
    let text = report(&Report {
        program: "applinker",
        version: "0.6.0",
        at: "2026-12-04T10:00:00.000Z",
        thread: "main",
        panic: "panicked at src/x.rs:1:2:\nboum",
        backtrace: "0: main",
        recent: "ligne 1\r\n",
    });
    assert!(text.starts_with("Rapport de plantage d'App Linker — rien n'a été envoyé."));
    for part in [
        "applinker 0.6.0",
        "2026-12-04T10:00:00.000Z",
        "boum",
        "0: main",
        "ligne 1",
    ] {
        assert!(text.contains(part), "{part} absent de :\n{text}");
    }
}

#[test]
fn tail_keeps_the_last_lines() {
    assert_eq!(tail("a\nb\r\nc\n", 2), "b\r\nc\r\n");
    assert_eq!(tail("a", 5), "a\r\n");
    assert_eq!(tail("", 5), "");
}

#[test]
fn reports_are_named_by_time_and_pruned() {
    let t = TempDir::new("prune");
    for minute in 0..7 {
        let at = format!("2026-12-04T10:0{minute}:00.123Z");
        let path = write(&t.0, &at, "x").unwrap();
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            format!("crash-2026-12-04T10-0{minute}-00Z.txt")
        );
    }
    let kept: Vec<String> = reports(&t.0)
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(kept.len(), KEEP);
    assert_eq!(
        kept[0], "crash-2026-12-04T10-02-00Z.txt",
        "les plus anciens partent"
    );
}

#[test]
fn a_new_report_is_announced_once() {
    let t = TempDir::new("seen");
    fs::create_dir_all(&t.0).unwrap();
    assert_eq!(take_unseen(&t.0), None, "aucun rapport");
    let first = write(&t.0, "2026-12-04T10:00:00.000Z", "x").unwrap();
    assert_eq!(take_unseen(&t.0), Some(first));
    assert_eq!(take_unseen(&t.0), None, "déjà signalé");
    let second = write(&t.0, "2026-12-05T08:00:00.000Z", "y").unwrap();
    assert_eq!(take_unseen(&t.0), Some(second));
}
