//! Instance unique (exécuté sur le runner Windows).
#![cfg(windows)]

use applinker_platform::SingleInstance;

#[test]
fn second_acquire_is_refused_until_release() {
    let first = SingleInstance::acquire().ok().flatten();
    assert!(first.is_some(), "le premier verrou doit être obtenu");
    assert!(matches!(SingleInstance::acquire(), Ok(None)));
    drop(first);
    assert!(matches!(SingleInstance::acquire(), Ok(Some(_))));
}
