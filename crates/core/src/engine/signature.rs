//! Correspondance entre une image de processus et les apps configurées.

use crate::model::{App, LaunchTarget};

/// Indique si `image` (chemin complet du processus) correspond à la signature de détection de `app`.
///
/// Une entrée de `detect` contenant `\` est un chemin complet ; sinon un nom d'image.
/// Sans `detect`, l'exécutable de lancement (ou son seul nom si `matchByName`).
#[must_use]
pub fn matches(app: &App, image: &str) -> bool {
    let image = normalize(image);
    if !app.detect.is_empty() {
        return app.detect.iter().any(|entry| entry_matches(entry, &image));
    }
    match &app.launch {
        LaunchTarget::Exe { exe, .. } if app.match_by_name => {
            file_name(&image) == file_name(&normalize(exe))
        }
        LaunchTarget::Exe { exe, .. } => image == normalize(exe),
        LaunchTarget::Uri { .. } | LaunchTarget::Aumid { .. } => false,
    }
}

/// Noms d'image (minuscules) qui peuvent correspondre à `app` : sert à filtrer au plus tôt
/// les processus à observer, avant toute lecture de chemin complet.
#[must_use]
pub fn file_names(app: &App) -> Vec<String> {
    if !app.detect.is_empty() {
        return app
            .detect
            .iter()
            .map(|e| file_name(&normalize(e)).to_owned())
            .collect();
    }
    match &app.launch {
        LaunchTarget::Exe { exe, .. } => vec![file_name(&normalize(exe)).to_owned()],
        LaunchTarget::Uri { .. } | LaunchTarget::Aumid { .. } => Vec::new(),
    }
}

fn entry_matches(entry: &str, image: &str) -> bool {
    let entry = normalize(entry);
    if entry.contains('\\') {
        entry == image
    } else {
        file_name(image) == entry
    }
}

/// Windows ignore la casse et accepte `/` : on compare en minuscules avec `\`.
fn normalize(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(exe: &str, detect: &[&str], by_name: bool) -> App {
        let mut app = App::exe("a", exe);
        app.detect = detect.iter().map(|s| (*s).to_owned()).collect();
        app.match_by_name = by_name;
        app
    }

    #[test]
    fn launch_exe_is_the_default_signature() {
        let a = app(r"C:\Games\Dofus\Dofus.exe", &[], false);
        assert!(matches(&a, r"c:\games\dofus\DOFUS.EXE"));
        assert!(!matches(&a, r"D:\Other\Dofus.exe"));
    }

    #[test]
    fn match_by_name_ignores_the_folder() {
        let a = app(r"C:\App\app-1.2\Tool.exe", &[], true);
        assert!(matches(&a, r"C:\App\app-1.3\tool.exe"));
    }

    #[test]
    fn detect_names_and_paths() {
        let a = app(
            r"C:\Discord\Update.exe",
            &["Discord.exe", r"C:\Other\Helper.exe"],
            false,
        );
        assert!(matches(&a, r"C:\Discord\app-1.0\Discord.exe"));
        assert!(matches(&a, "C:/Other/helper.exe"));
        assert!(
            !matches(&a, r"C:\Discord\Update.exe"),
            "le launcher n'est pas l'app"
        );
        assert_eq!(file_names(&a), ["discord.exe", "helper.exe"]);
    }
}
