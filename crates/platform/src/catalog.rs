//! Catalogue des apps de l'utilisateur pour le sélecteur de l'interface (#68) : apps installées
//! (liste « Toutes les applications » du menu Démarrer) et apps ouvertes. Types et filtres purs ;
//! l'énumération est dans `windows::catalog`. Rien n'est gardé : tout est recalculé à la demande.

use std::collections::HashSet;

use applinker_core::LaunchTarget;

/// Provenance d'une app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Desktop,
    Store,
}

/// Une app proposée, prête à devenir une app de la configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Nom localisé affiché par Windows.
    pub name: String,
    /// Éditeur (vide s'il est inconnu).
    pub publisher: String,
    pub source: Source,
    pub target: LaunchTarget,
    /// Noms d'image à surveiller (vide : celui de l'exécutable).
    pub detect: Vec<String>,
    /// Désignation shell, pour l'icône.
    pub parsing_name: String,
}

/// Mots qui désignent un désinstalleur, une aide ou une documentation, pas une app.
const NOISE: [&str; 12] = [
    "uninstall",
    "désinstaller",
    "deinstallieren",
    "désinstallation",
    "readme",
    "read me",
    "release notes",
    "help",
    "aide",
    "documentation",
    "manual",
    "website",
];

/// Extensions de cibles qui ne sont pas des apps.
const NOT_APPS: [&str; 7] = [".chm", ".html", ".htm", ".url", ".txt", ".pdf", ".msc"];

/// Garde les vraies apps, une seule fois par cible (la première rencontrée), triées par nom.
#[must_use]
pub fn curate(entries: Vec<Entry>) -> Vec<Entry> {
    let mut seen = HashSet::new();
    let mut kept: Vec<Entry> = entries
        .into_iter()
        .filter(|e| !is_noise(e))
        .filter(|e| seen.insert(key(&e.target)))
        .collect();
    kept.sort_by_cached_key(|e| e.name.to_lowercase());
    kept
}

fn is_noise(entry: &Entry) -> bool {
    let name = entry.name.to_lowercase();
    if entry.name.trim().is_empty() || NOISE.iter().any(|w| name.contains(w)) {
        return true;
    }
    let LaunchTarget::Exe { exe, .. } = &entry.target else {
        return false;
    };
    let exe = exe.to_lowercase();
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(&exe);
    NOT_APPS.iter().any(|ext| exe.ends_with(ext))
        || !exe.ends_with(".exe")
        || file.starts_with("unins")
        || file.contains("uninstall")
}

/// Clé de dédoublonnage : la cible, sans casse.
fn key(target: &LaunchTarget) -> String {
    match target {
        LaunchTarget::Exe { exe, args, .. } => format!("{}|{}", exe.to_lowercase(), args.join(" ")),
        LaunchTarget::Uri { uri } => uri.to_lowercase(),
        LaunchTarget::Aumid { aumid } => aumid.to_lowercase(),
    }
}

/// Exécutable d'une app du Microsoft Store, lu dans son `AppxManifest.xml` :
/// attribut `Executable` de l'élément `<Application Id="…">`.
#[must_use]
pub fn manifest_executable(manifest: &str, app_id: &str) -> Option<String> {
    let mut rest = manifest;
    while let Some(start) = rest.find("<Application ") {
        let element = &rest[start..];
        let end = element.find('>')?;
        let tag = &element[..end];
        if attribute(tag, "Id") == Some(app_id) {
            return attribute(tag, "Executable")
                .map(|exe| exe.rsplit(['\\', '/']).next().unwrap_or(exe).to_owned());
        }
        rest = &element[end..];
    }
    None
}

/// Adresse d'un raccourci Internet (`.url`, ex. un jeu Steam : `steam://rungameid/440`).
/// Les adresses web sont refusées : les liens web sont une autre notion (#48), jamais une app.
#[must_use]
pub fn internet_shortcut(text: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_section = line.eq_ignore_ascii_case("[InternetShortcut]");
        } else if in_section
            && let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case("URL")
        {
            let url = value.trim();
            let scheme = url.split_once(':').map(|(s, _)| s.to_ascii_lowercase());
            let web = matches!(scheme.as_deref(), Some("http" | "https"));
            return (!web && applinker_core::validate::is_allowed_uri(url)).then(|| url.to_owned());
        }
    }
    None
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!(" {name}=\"");
    let start = tag.find(&marker)? + marker.len();
    let len = tag[start..].find('"')?;
    Some(&tag[start..start + len])
}

#[cfg(test)]
mod tests;
