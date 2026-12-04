//! Profils (#159) : format du fichier, validation des profils rangés.

use applinker_core::{Config, ProfileId, ValidationError};

const TWO_PROFILES: &str = r#"{
  "schemaVersion": 2,
  "apps": [{"id": "a", "name": "A", "launch": {"exe": "C:\\A.exe"}}],
  "folders": [],
  "profiles": [
    {"id": "bureau", "name": "Bureau"},
    {"id": "portable", "name": "Portable",
     "apps": [{"id": "b", "name": "B", "launch": {"uri": "steam://run/1"}}]}
  ],
  "activeProfile": "bureau"
}"#;

#[test]
fn profiles_round_trip_and_a_single_profile_writes_nothing() -> Result<(), serde_json::Error> {
    let config: Config = serde_json::from_str(TWO_PROFILES)?;
    assert_eq!(config.active_profile, Some(ProfileId("bureau".into())));
    let again: Config = serde_json::from_str(&serde_json::to_string(&config)?)?;
    assert_eq!(again, config);
    let plain = serde_json::to_string(&Config::default())?;
    assert!(!plain.contains("profiles") && !plain.contains("activeProfile"));
    Ok(())
}

#[test]
fn stored_profiles_are_validated_as_if_active() -> Result<(), serde_json::Error> {
    let config: Config = serde_json::from_str(TWO_PROFILES)?;
    let errors = config.validate().err().unwrap_or_default();
    assert!(
        matches!(
            errors.as_slice(),
            [ValidationError::InProfile(p, e)]
                if p.0 == "portable" && matches!(**e, ValidationError::MissingDetection(_))
        ),
        "app du profil rangé sans détection : {errors:?}"
    );
    let mut config = config;
    config.profiles[1].apps[0].detect = vec!["Game.exe".into()];
    assert!(config.validate().is_ok());
    config.active_profile = Some(ProfileId("absent".into()));
    assert!(
        config
            .validate()
            .err()
            .unwrap_or_default()
            .contains(&ValidationError::InvalidProfiles)
    );
    Ok(())
}
