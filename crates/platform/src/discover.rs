//! « Détecter le bon processus » (#117) : partie pure. Parmi les processus apparus après le
//! lancement d'une app (launcher, `Update.exe`…), lequel est vraisemblablement l'app elle-même.
//! L'observation, bornée et voulue par l'utilisateur, est dans `windows::discover`.

/// Durée maximale d'observation après le lancement.
pub const OBSERVE_MS: u64 = 30_000;
/// Une fenêtre restée ouverte ce temps-là clôt l'observation plus tôt.
pub const SETTLE_MS: u64 = 5_000;
/// Nombre de propositions montrées.
pub const MAX_CANDIDATES: usize = 5;

/// Processus apparu pendant l'observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// Chemin complet de l'exécutable.
    pub image: String,
    /// A eu une fenêtre d'app visible.
    pub windowed: bool,
    /// Ordre d'apparition (0 : le premier).
    pub order: usize,
}

/// Images proposées, de la plus probable à la moins probable : ni l'exécutable lancé, ni un
/// composant de Windows, sans doublon. D'abord celles qui ont une fenêtre (les assistants d'un
/// launcher n'en ont pas), puis le dossier d'installation le plus proche de l'exécutable lancé
/// (même éditeur), puis le premier apparu.
#[must_use]
pub fn rank(seen: &[Seen], launched: Option<&str>, system_root: &str) -> Vec<String> {
    let launched = launched.map(normalize);
    let system = format!("{}\\", normalize(system_root));
    let mut kept: Vec<&Seen> = Vec::new();
    for s in seen {
        let image = normalize(&s.image);
        if launched.as_deref() == Some(image.as_str()) || image.starts_with(&system) {
            continue;
        }
        match kept.iter_mut().find(|k| normalize(&k.image) == image) {
            Some(k) if s.windowed && !k.windowed => *k = s,
            Some(_) => {}
            None => kept.push(s),
        }
    }
    let shared = |s: &Seen| {
        launched
            .as_deref()
            .map_or(0, |l| shared_dirs(l, &normalize(&s.image)))
    };
    kept.sort_by_key(|s| (!s.windowed, std::cmp::Reverse(shared(s)), s.order));
    kept.into_iter()
        .take(MAX_CANDIDATES)
        .map(|s| s.image.clone())
        .collect()
}

/// Nombre de dossiers en commun (le lecteur ne compte pas : tout est sur `C:`).
fn shared_dirs(a: &str, b: &str) -> usize {
    let dirs = |p: &str| -> Vec<String> {
        let parts: Vec<&str> = p.split('\\').collect();
        parts[1..parts.len().saturating_sub(1).max(1)]
            .iter()
            .map(|s| (*s).to_owned())
            .collect()
    };
    dirs(a)
        .iter()
        .zip(dirs(b).iter())
        .take_while(|(x, y)| x == y)
        .count()
}

fn normalize(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(image: &str, windowed: bool, order: usize) -> Seen {
        Seen {
            image: image.into(),
            windowed,
            order,
        }
    }

    const LOCAL: &str = r"C:\Users\Moi\AppData\Local";

    #[test]
    fn the_launcher_proposes_the_game_it_opened() {
        let launcher = format!(r"{LOCAL}\Programs\Ankama Launcher\Ankama Launcher.exe");
        let found = rank(
            &[
                seen(&launcher, true, 0),
                seen(r"C:\Program Files\Mozilla Firefox\firefox.exe", true, 1),
                seen(&format!(r"{LOCAL}\Ankama\Dofus\Dofus.exe"), true, 2),
                seen(
                    &format!(r"{LOCAL}\Programs\Ankama Launcher\zaap-helper.exe"),
                    false,
                    3,
                ),
                seen(r"C:\Windows\System32\conhost.exe", false, 4),
            ],
            Some(&launcher),
            r"C:\Windows",
        );
        assert_eq!(
            found,
            [
                format!(r"{LOCAL}\Ankama\Dofus\Dofus.exe"),
                r"C:\Program Files\Mozilla Firefox\firefox.exe".to_owned(),
                format!(r"{LOCAL}\Programs\Ankama Launcher\zaap-helper.exe"),
            ],
            "fenêtre, puis même éditeur ; ni le launcher ni Windows"
        );
    }

    #[test]
    fn discord_update_proposes_discord() {
        let update = format!(r"{LOCAL}\Discord\Update.exe");
        let discord = format!(r"{LOCAL}\Discord\app-1.0.9\Discord.exe");
        let found = rank(
            &[
                seen(&discord, false, 0),
                seen(&discord, true, 1),
                seen(r"C:\Tools\Other.exe", true, 2),
            ],
            Some(&update),
            r"C:\Windows",
        );
        assert_eq!(
            found,
            [discord, r"C:\Tools\Other.exe".to_owned()],
            "sans doublon"
        );
    }

    #[test]
    fn without_a_launched_path_windows_come_first_then_order() {
        let found = rank(
            &[
                seen(r"C:\A\helper.exe", false, 0),
                seen(r"C:\B\Game.exe", true, 1),
            ],
            None,
            r"C:\Windows",
        );
        assert_eq!(found, [r"C:\B\Game.exe", r"C:\A\helper.exe"]);
    }
}
