//! Démarrage avec Windows : règles pures (ligne de commande, état « désactivé par l'utilisateur »).

/// Nom de la valeur sous `HKCU\…\Run` et `…\StartupApproved\Run`.
pub const VALUE_NAME: &str = "AppLinker";

/// Situation du démarrage automatique après synchronisation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Autostart {
    /// App Linker démarre avec Windows.
    On,
    /// Désactivé dans les réglages d'App Linker.
    Off,
    /// Désactivé par l'utilisateur dans le Gestionnaire des tâches ou Paramètres › Applications › Démarrage :
    /// App Linker ne réactive jamais l'entrée de lui-même.
    BlockedByUser,
}

/// Ligne de commande enregistrée : chemin entre guillemets puis `--background`.
#[must_use]
pub fn command_line(exe: &str) -> String {
    format!("\"{exe}\" --background")
}

/// Une valeur `StartupApproved` (REG_BINARY de 12 octets) dont le premier octet est impair
/// signale une désactivation par l'utilisateur (0x02 = actif, 0x03 = désactivé).
#[must_use]
pub fn approval_blocks(data: &[u8]) -> bool {
    data.first().is_some_and(|b| b & 1 == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_paths_with_spaces() {
        assert_eq!(
            command_line(r"C:\Users\Jo Doe\AppData\Local\AppLinker\applinker.exe"),
            r#""C:\Users\Jo Doe\AppData\Local\AppLinker\applinker.exe" --background"#
        );
    }

    #[test]
    fn approval_flags() {
        assert!(!approval_blocks(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(approval_blocks(&[
            0x03, 0, 0, 0, 0, 0, 0, 0, 0x8c, 0x2f, 0, 0
        ]));
        assert!(!approval_blocks(&[]));
    }
}
