//! Expansion des variables d'environnement Windows (`%LOCALAPPDATA%\…`) dans les chemins de la configuration.
//!
//! Pure : la lecture des variables est injectée.

use crate::model::{Config, LaunchTarget};

/// Remplace chaque `%NOM%` connu ; une variable inconnue est laissée telle quelle.
#[must_use]
pub fn expand(text: &str, lookup: &impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => {
                let name = &after[..end];
                match lookup(name) {
                    Some(value) => out.push_str(&value),
                    None => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

impl LaunchTarget {
    /// Développe les variables d'environnement de l'exécutable et du répertoire de travail.
    pub fn expand(&mut self, lookup: &impl Fn(&str) -> Option<String>) {
        if let Self::Exe {
            exe, working_dir, ..
        } = self
        {
            *exe = expand(exe, lookup);
            if let Some(dir) = working_dir {
                *dir = expand(dir, lookup);
            }
        }
    }
}

impl Config {
    /// Copie de la configuration avec les variables d'environnement développées dans les chemins
    /// (exécutable, répertoire de travail, signatures de détection).
    #[must_use]
    pub fn expanded(&self, lookup: &impl Fn(&str) -> Option<String>) -> Self {
        let mut config = self.clone();
        for app in &mut config.apps {
            app.launch.expand(lookup);
            for entry in &mut app.detect {
                *entry = expand(entry, lookup);
            }
        }
        config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(name: &str) -> Option<String> {
        name.eq_ignore_ascii_case("LOCALAPPDATA")
            .then(|| r"C:\Users\Jo\AppData\Local".to_owned())
    }

    #[test]
    fn known_variables_are_expanded() {
        assert_eq!(
            expand(r"%LOCALAPPDATA%\Discord\Update.exe", &env),
            r"C:\Users\Jo\AppData\Local\Discord\Update.exe"
        );
    }

    #[test]
    fn unknown_or_unclosed_are_kept() {
        assert_eq!(expand(r"%NOPE%\a.exe", &env), r"%NOPE%\a.exe");
        assert_eq!(expand("100% sûr", &env), "100% sûr");
        assert_eq!(expand("%%", &env), "%%");
    }
}
