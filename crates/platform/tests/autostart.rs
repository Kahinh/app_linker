//! Entrée de démarrage dans le registre. Modifie `HKCU\…\Run` : exécuté seulement en CI
//! (variable `CI`), jamais sur un poste de développement.
#![cfg(windows)]

use applinker_platform::autostart::Autostart;
use applinker_platform::sync_autostart;

#[test]
fn entry_is_written_updated_and_removed() {
    if std::env::var_os("CI").is_none() {
        return;
    }
    assert_eq!(
        sync_autostart(true, r"C:\Old\applinker.exe").ok(),
        Some(Autostart::On)
    );
    assert_eq!(
        sync_autostart(true, r"C:\New path\applinker.exe").ok(),
        Some(Autostart::On)
    );
    assert_eq!(sync_autostart(false, "").ok(), Some(Autostart::Off));
    assert_eq!(
        sync_autostart(false, "").ok(),
        Some(Autostart::Off),
        "suppression idempotente"
    );
}
