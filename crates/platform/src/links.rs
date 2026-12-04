//! Ouverture des liens d'un dossier (#46) : une fenêtre par navigateur, un onglet par lien.
//!
//! Logique pure (testable partout) : choix du navigateur de chaque lien, regroupement, arguments
//! de la ligne de commande. La lecture du registre et le lancement sont dans `windows::browsers`.

/// Navigateur installé (`StartMenuInternet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Browser {
    /// Nom de la clé, stable : c'est ce que la configuration retient (`FIREFOX.EXE`).
    pub id: String,
    pub name: String,
    pub exe: String,
}

/// Un lien à ouvrir et son navigateur (`None` : celui de Windows).
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub url: &'a str,
    pub browser: Option<&'a str>,
}

/// Liens ouverts ensemble : un navigateur et ses onglets, ou le shell (`exe` absent) qui ouvre
/// chaque adresse avec son gestionnaire (protocole d'app, navigateur par défaut inconnu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    pub exe: Option<String>,
    pub urls: Vec<String>,
}

/// Bilan d'une ouverture de liens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Navigateurs choisis mais introuvables, remplacés par celui de Windows.
    pub missing: Vec<String>,
    /// Premier échec de lancement, pour l'utilisateur.
    pub failure: Option<String>,
    /// Navigateurs lancés (chemins), dont la nouvelle fenêtre peut être placée (#69).
    pub browsers: Vec<String>,
}

/// Familles dont la ligne de commande accepte plusieurs adresses dans une même fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Chromium,
    Firefox,
    Other,
}

/// Regroupe les liens par navigateur, dans l'ordre de leur première apparition. Un navigateur
/// choisi mais introuvable (désinstallé) cède la place à celui de Windows : son nom est renvoyé
/// pour l'avertissement.
#[must_use]
pub fn plan(
    requests: &[Request<'_>],
    browsers: &[Browser],
    default_exe: Option<&str>,
) -> (Vec<Batch>, Vec<String>) {
    let mut batches: Vec<Batch> = Vec::new();
    let mut missing = Vec::new();
    for request in requests {
        let chosen = request.browser.and_then(|id| {
            let found = browsers.iter().find(|b| b.id.eq_ignore_ascii_case(id));
            if found.is_none() && !missing.iter().any(|m: &String| m == id) {
                missing.push(id.to_owned());
            }
            found.map(|b| b.exe.as_str())
        });
        // Un protocole d'app (`steam://`) n'est pas une page : son gestionnaire l'ouvre.
        let exe = is_web(request.url)
            .then(|| chosen.or(default_exe))
            .flatten()
            .map(str::to_owned);
        let same = |b: &&mut Batch| match (&b.exe, &exe) {
            (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
            (None, None) => true,
            _ => false,
        };
        match batches.iter_mut().find(|b| same(b)) {
            Some(batch) => batch.urls.push(request.url.to_owned()),
            None => batches.push(Batch {
                exe,
                urls: vec![request.url.to_owned()],
            }),
        }
    }
    (batches, missing)
}

/// Adresse de page web, confiée au navigateur.
#[must_use]
pub fn is_web(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

#[must_use]
pub fn family(exe: &str) -> Family {
    let name = exe
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe)
        .to_ascii_lowercase();
    match name.as_str() {
        "chrome.exe" | "msedge.exe" | "brave.exe" | "vivaldi.exe" | "chromium.exe"
        | "opera.exe" | "thorium.exe" => Family::Chromium,
        "firefox.exe" | "librewolf.exe" | "waterfox.exe" | "floorp.exe" | "zen.exe" => {
            Family::Firefox
        }
        _ => Family::Other,
    }
}

/// Arguments du navigateur : toutes les adresses d'un coup, dans une nouvelle fenêtre
/// (`dedicated`) ou en onglets de la fenêtre courante. Les adresses (validées : elles commencent
/// par un schéma) ne peuvent pas être prises pour des options.
#[must_use]
pub fn arguments(family: Family, urls: &[String], dedicated: bool) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    match family {
        Family::Chromium => {
            if dedicated {
                args.push("--new-window".into());
            }
            // Fin des options : la suite n'est que des adresses.
            args.push("--".into());
            args.extend(urls.iter().cloned());
        }
        Family::Firefox => {
            for (i, url) in urls.iter().enumerate() {
                let flag = if dedicated && i == 0 {
                    "-new-window"
                } else {
                    "-new-tab"
                };
                args.push(flag.into());
                args.push(url.clone());
            }
        }
        Family::Other => args.extend(urls.iter().cloned()),
    }
    args
}

/// Exécutable d'une commande d'ouverture du registre (`"C:\…\firefox.exe" -osint -url "%1"`).
#[must_use]
pub fn exe_of_command(command: &str) -> Option<String> {
    crate::cmdline::split(command)
        .into_iter()
        .next()
        .filter(|exe| exe.to_ascii_lowercase().ends_with(".exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn browser(id: &str, exe: &str) -> Browser {
        Browser {
            id: id.into(),
            name: id.into(),
            exe: exe.into(),
        }
    }

    const FIREFOX: &str = r"C:\Program Files\Mozilla Firefox\firefox.exe";
    const CHROME: &str = r"C:\Program Files\Google\Chrome\Application\chrome.exe";

    #[test]
    fn links_are_grouped_by_browser_in_order() {
        let browsers = [
            browser("FIREFOX.EXE", FIREFOX),
            browser("Google Chrome", CHROME),
        ];
        let requests = [
            Request {
                url: "https://google.com",
                browser: Some("firefox.exe"),
            },
            Request {
                url: "https://facebook.com",
                browser: Some("Google Chrome"),
            },
            Request {
                url: "https://exemple.com",
                browser: Some("FIREFOX.EXE"),
            },
        ];
        let (batches, missing) = plan(&requests, &browsers, Some(CHROME));
        assert!(missing.is_empty());
        assert_eq!(
            batches,
            vec![
                Batch {
                    exe: Some(FIREFOX.into()),
                    urls: vec!["https://google.com".into(), "https://exemple.com".into()],
                },
                Batch {
                    exe: Some(CHROME.into()),
                    urls: vec!["https://facebook.com".into()]
                },
            ]
        );
    }

    #[test]
    fn a_missing_browser_falls_back_to_the_default_and_is_reported() {
        let requests = [
            Request {
                url: "https://a.example",
                browser: Some("Opera"),
            },
            Request {
                url: "https://b.example",
                browser: None,
            },
            Request {
                url: "steam://rungameid/440",
                browser: None,
            },
        ];
        let (batches, missing) = plan(&requests, &[], Some(CHROME));
        assert_eq!(missing, vec!["Opera".to_owned()]);
        assert_eq!(batches.len(), 2);
        assert_eq!(
            batches[0].urls.len(),
            2,
            "un seul onglet par lien, une seule fenêtre"
        );
        assert_eq!(
            batches[1].exe, None,
            "protocole d'app : confié à son gestionnaire"
        );

        let (batches, _) = plan(&requests[1..2], &[], None);
        assert_eq!(
            batches[0].exe, None,
            "navigateur par défaut inconnu : le shell"
        );
    }

    #[test]
    fn command_lines_open_one_window_with_one_tab_per_link() {
        let urls = vec![
            "https://a.example".to_owned(),
            "https://b.example".to_owned(),
        ];
        assert_eq!(
            arguments(family(CHROME), &urls, true),
            [
                "--new-window",
                "--",
                "https://a.example",
                "https://b.example"
            ]
        );
        assert_eq!(
            arguments(family(CHROME), &urls, false),
            ["--", "https://a.example", "https://b.example"]
        );
        assert_eq!(
            arguments(family(FIREFOX), &urls, true),
            [
                "-new-window",
                "https://a.example",
                "-new-tab",
                "https://b.example"
            ]
        );
        assert_eq!(
            arguments(family(FIREFOX), &urls, false),
            [
                "-new-tab",
                "https://a.example",
                "-new-tab",
                "https://b.example"
            ]
        );
        assert_eq!(arguments(Family::Other, &urls, true), urls);
    }

    #[test]
    fn registry_commands_give_their_executable() {
        assert_eq!(
            exe_of_command(r#""C:\Program Files\Mozilla Firefox\firefox.exe" -osint -url "%1""#),
            Some(FIREFOX.into())
        );
        assert_eq!(exe_of_command("rundll32.dll,Open %1"), None);
        assert!(is_web("HTTPS://exemple.com"));
        assert!(!is_web("steam://rungameid/440"));
    }
}
