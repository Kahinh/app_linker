//! Migrations de schéma : chaque étape transforme la version N en N+1.

use applinker_core::SCHEMA_VERSION;
use serde_json::Value;

use crate::ConfigError;

type Step = fn(&mut Value);

/// `STEPS[i]` migre de la version `i` vers `i + 1`. La version 0 désigne un fichier sans `schemaVersion`.
const STEPS: &[Step] = &[v0_to_v1, v1_to_v2];

/// Version de schéma d'un document (0 : fichier sans `schemaVersion`).
pub(crate) fn version_of(doc: &Value) -> u64 {
    doc.get("schemaVersion")
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

/// Amène un document JSON à la version courante.
pub(crate) fn to_current(mut doc: Value) -> Result<Value, ConfigError> {
    let found = version_of(&doc);
    if found > u64::from(SCHEMA_VERSION) {
        return Err(ConfigError::TooNew { found });
    }
    for step in STEPS
        .iter()
        .skip(usize::try_from(found).unwrap_or(usize::MAX))
    {
        step(&mut doc);
    }
    Ok(doc)
}

/// v0 : fichiers écrits à la main avant l'introduction du champ de version.
fn v0_to_v1(doc: &mut Value) {
    if let Some(obj) = doc.as_object_mut() {
        obj.insert("schemaVersion".into(), Value::from(1));
    }
}

/// v2 : liens web (#46), champs facultatifs. Rien à transformer ; le numéro protège une
/// version antérieure, qui refuserait un dossier fait d'une app et de liens.
fn v1_to_v2(doc: &mut Value) {
    if let Some(obj) = doc.as_object_mut() {
        obj.insert("schemaVersion".into(), Value::from(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steps_cover_every_version() {
        assert_eq!(STEPS.len(), SCHEMA_VERSION as usize);
    }

    #[test]
    fn missing_version_is_v0() {
        let doc = to_current(json!({ "apps": [] })).unwrap_or_default();
        assert_eq!(doc["schemaVersion"], SCHEMA_VERSION);
    }

    #[test]
    fn newer_version_is_refused() {
        assert!(matches!(
            to_current(json!({ "schemaVersion": 99 })),
            Err(ConfigError::TooNew { found: 99 })
        ));
    }
}
