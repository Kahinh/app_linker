//! Conservation des champs inconnus lors de la réécriture.
//!
//! Les objets sont fusionnés clé par clé ; les tableaux d'objets portant un `id`
//! (apps, dossiers) sont appariés par `id`.

use serde_json::{Map, Value};

/// Ajoute à `new` les champs de `old` qu'il ne connaît pas.
pub(crate) fn keep_unknown(new: &mut Value, old: &Value) {
    match (new, old) {
        (Value::Object(n), Value::Object(o)) => merge_objects(n, o),
        (Value::Array(n), Value::Array(o)) => {
            for item in n.iter_mut() {
                if let Some(prev) =
                    id_of(item).and_then(|id| o.iter().find(|p| id_of(p) == Some(id)))
                {
                    keep_unknown(item, prev);
                }
            }
        }
        _ => {}
    }
}

fn merge_objects(new: &mut Map<String, Value>, old: &Map<String, Value>) {
    for (key, old_value) in old {
        match new.get_mut(key) {
            Some(new_value) => keep_unknown(new_value, old_value),
            None if !is_known_optional(key) => {
                new.insert(key.clone(), old_value.clone());
            }
            None => {}
        }
    }
}

fn id_of(v: &Value) -> Option<&str> {
    v.get("id").and_then(Value::as_str)
}

/// Champs connus omis à l'écriture quand ils valent leur défaut : leur absence
/// est volontaire et ne doit pas être « restaurée » depuis l'ancien fichier.
fn is_known_optional(key: &str) -> bool {
    matches!(
        key,
        "args"
            | "workingDir"
            | "detect"
            | "startMinimized"
            | "launchDelayMs"
            | "forceKill"
            | "matchByName"
            | "startsWithoutWindow"
            | "mainApp"
            | "autoLaunch"
            | "closePolicy"
            | "closeScope"
            | "closeDelayMs"
            | "launchOnStartupReconcile"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unknown_fields_survive_at_every_level() {
        let old = json!({
            "schemaVersion": 1, "futureTop": 1,
            "apps": [{ "id": "a", "name": "A", "futureApp": true }, { "id": "gone", "x": 1 }],
            "settings": { "futureSetting": "x" }
        });
        let mut new = json!({
            "schemaVersion": 1,
            "apps": [{ "id": "a", "name": "A2" }],
            "settings": {}
        });
        keep_unknown(&mut new, &old);
        assert_eq!(new["futureTop"], 1);
        assert_eq!(new["apps"][0]["futureApp"], true);
        assert_eq!(new["apps"][0]["name"], "A2", "la nouvelle valeur gagne");
        assert_eq!(
            new["apps"].as_array().map(Vec::len),
            Some(1),
            "une app supprimée ne revient pas"
        );
        assert_eq!(new["settings"]["futureSetting"], "x");
    }

    #[test]
    fn known_optional_fields_can_be_removed() {
        let old = json!({ "apps": [{ "id": "a", "startMinimized": true }] });
        let mut new = json!({ "apps": [{ "id": "a" }] });
        keep_unknown(&mut new, &old);
        assert!(new["apps"][0].get("startMinimized").is_none());
    }
}
