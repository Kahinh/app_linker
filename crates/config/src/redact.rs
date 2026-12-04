//! Configuration masquée pour le diagnostic (#141) : les arguments de lancement (`--token=…`)
//! et la partie après le chemin d'une URI (`?code=…`) n'ont rien à faire dans un fichier que
//! l'utilisateur peut joindre à une issue publique.

use serde_json::Value;

const MASK: &str = "<masqué>";

/// Texte de configuration masqué ; `None` s'il n'est pas du JSON (il n'est alors pas joint :
/// rien ne dit ce qu'il contient).
#[must_use]
pub fn redact(text: &str) -> Option<String> {
    let mut config: Value = serde_json::from_str(text).ok()?;
    if let Some(apps) = config.get_mut("apps").and_then(Value::as_array_mut) {
        for launch in apps.iter_mut().filter_map(|a| a.get_mut("launch")) {
            redact_launch(launch);
        }
    }
    serde_json::to_string_pretty(&config).ok()
}

fn redact_launch(launch: &mut Value) {
    if let Some(args) = launch.get_mut("args").and_then(Value::as_array_mut) {
        for arg in args.iter_mut() {
            *arg = Value::from(MASK);
        }
    }
    if let Some(uri) = launch.get_mut("uri")
        && let Some(text) = uri.as_str()
    {
        *uri = Value::from(redact_uri(text));
    }
}

/// Garde le schéma, l'hôte et le chemin ; masque la requête et le fragment.
fn redact_uri(uri: &str) -> String {
    match uri.find(['?', '#']) {
        Some(at) => format!("{}{}{MASK}", &uri[..at], &uri[at..=at]),
        None => uri.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_and_uri_queries_are_masked() {
        let text = r#"{"schemaVersion":1,"apps":[
            {"id":"a","launch":{"exe":"C:\\A.exe","args":["--token=secret","-v"]}},
            {"id":"b","launch":{"uri":"steam://run/42?code=secret#frag"}},
            {"id":"c","launch":{"uri":"ms-settings:display"}}],"futur":{"x":1}}"#;
        let out = redact(text).unwrap_or_default();
        assert!(!out.contains("secret"), "{out}");
        assert!(
            out.contains(r#""<masqué>","#),
            "le nombre d'arguments reste visible"
        );
        assert!(out.contains("steam://run/42?<masqué>"), "{out}");
        assert!(out.contains("ms-settings:display"));
        assert!(
            out.contains(r"C:\\A.exe") && out.contains("futur"),
            "le reste est intact"
        );
    }

    #[test]
    fn a_file_that_is_not_json_is_not_attached() {
        assert_eq!(redact("{ pas du json --token=secret"), None);
    }
}
