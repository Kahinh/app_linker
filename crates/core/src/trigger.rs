//! Déclenchement avancé (#66) : conditions d'activation, raccourci clavier global et cascade.
//!
//! Tout est pur : l'environnement (heure locale, secteur, écrans) est relevé par le résident au
//! moment d'un déclenchement seulement, jamais sur minuterie.

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::model::{Config, Folder, FolderId, Mode};

/// Minutes dans une journée.
pub const DAY_MINUTES: u16 = 24 * 60;

/// Conditions à réunir pour qu'un déclencheur active le dossier. « Ouvrir le dossier » les ignore :
/// c'est un choix explicite.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conditions {
    /// Plage horaire locale, fin exclue ; peut passer minuit (22:00 → 02:00).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<Hours>,
    /// Jours permis, 1 = lundi … 7 = dimanche ; vide : tous.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<u8>,
    /// Seulement sur secteur (pas sur batterie).
    #[serde(default, skip_serializing_if = "is_false")]
    pub on_ac_power: bool,
    /// Seulement avec un second écran branché.
    #[serde(default, skip_serializing_if = "is_false")]
    pub external_display: bool,
}

/// Plage horaire en minutes depuis minuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hours {
    pub from: u16,
    pub to: u16,
}

/// État du poste au moment d'un déclenchement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Environment {
    /// Minutes depuis minuit, heure locale.
    pub minute: u16,
    /// 1 = lundi … 7 = dimanche.
    pub weekday: u8,
    pub on_ac_power: bool,
    pub displays: u32,
}

impl Conditions {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// Les conditions sont-elles réunies ?
    #[must_use]
    pub fn allow(&self, env: &Environment) -> bool {
        self.hours.is_none_or(|h| h.contains(env.minute))
            && (self.days.is_empty() || self.days.contains(&env.weekday))
            && (!self.on_ac_power || env.on_ac_power)
            && (!self.external_display || env.displays >= 2)
    }

    /// Bien formées : heures dans la journée, plage non vide, jours de 1 à 7.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let hours = self
            .hours
            .is_none_or(|h| h.from < DAY_MINUTES && h.to < DAY_MINUTES && h.from != h.to);
        hours && self.days.iter().all(|d| (1..=7).contains(d))
    }
}

impl Hours {
    #[must_use]
    pub fn contains(self, minute: u16) -> bool {
        if self.from <= self.to {
            (self.from..self.to).contains(&minute)
        } else {
            minute >= self.from || minute < self.to
        }
    }
}

/// Modificateurs d'un raccourci (valeurs de `RegisterHotKey`).
pub const MOD_ALT: u32 = 0x1;
pub const MOD_CONTROL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
pub const MOD_WIN: u32 = 0x8;

/// Raccourci clavier global, lu depuis `Ctrl+Alt+D`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hotkey {
    /// Combinaison de `MOD_*`.
    pub modifiers: u32,
    /// Code de touche virtuelle Windows (`A`–`Z`, `0`–`9`, `F1`–`F24`).
    pub key: u32,
}

impl Hotkey {
    /// Analyse `Ctrl+Alt+D` (casse et espaces ignorés). Il faut Ctrl, Alt ou Win : une
    /// combinaison avec Maj seule volerait une lettre à la saisie.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut modifiers = 0;
        let mut key = None;
        for part in text.split('+').map(str::trim) {
            let flag = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => MOD_CONTROL,
                "alt" => MOD_ALT,
                "shift" | "maj" => MOD_SHIFT,
                "win" => MOD_WIN,
                _ => {
                    if key.replace(key_code(part)?).is_some() {
                        return None;
                    }
                    continue;
                }
            };
            if modifiers & flag != 0 {
                return None;
            }
            modifiers |= flag;
        }
        let key = key?;
        (modifiers & (MOD_CONTROL | MOD_ALT | MOD_WIN) != 0).then_some(Self { modifiers, key })
    }
}

impl fmt::Display for Hotkey {
    /// Forme canonique : `Ctrl+Alt+Maj+Win+Touche`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (flag, name) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
            (MOD_WIN, "Win"),
        ] {
            if self.modifiers & flag != 0 {
                write!(f, "{name}+")?;
            }
        }
        match self.key {
            0x70..=0x87 => write!(f, "F{}", self.key - 0x6F),
            k => write!(f, "{}", char::from_u32(k).unwrap_or('?')),
        }
    }
}

fn key_code(name: &str) -> Option<u32> {
    let upper = name.to_ascii_uppercase();
    let mut chars = upper.chars();
    match (chars.next(), chars.next()) {
        (Some(c @ ('A'..='Z' | '0'..='9')), None) => Some(u32::from(c)),
        (Some('F'), Some(_)) => match upper[1..].parse::<u32>() {
            Ok(n @ 1..=24) => Some(0x6F + n),
            _ => None,
        },
        _ => None,
    }
}

/// Applications d'un dossier capables de le déclencher.
#[must_use]
pub fn trigger_apps(folder: &Folder) -> Vec<&crate::model::AppId> {
    match folder.mode {
        Mode::Main => folder.main_app.iter().collect(),
        Mode::Group => folder.items.iter().collect(),
    }
}

/// Dossiers pris dans un cycle de cascade : A lance une app qui déclenche B, qui lance une app
/// qui déclenche A. Le moteur ne relancerait rien en double, mais la chaîne serait illisible.
#[must_use]
pub fn cascade_cycles(config: &Config) -> Vec<FolderId> {
    let folders: Vec<&Folder> = config.folders.iter().filter(|f| f.enabled).collect();
    let edges: HashMap<&FolderId, Vec<&FolderId>> = folders
        .iter()
        .filter(|a| a.cascade)
        .map(|a| {
            let next = folders
                .iter()
                .filter(|b| b.id != a.id && trigger_apps(b).iter().any(|t| a.items.contains(t)))
                .map(|b| &b.id)
                .collect();
            (&a.id, next)
        })
        .collect();
    folders
        .iter()
        .filter(|f| reaches(&edges, &f.id, &f.id, &mut HashSet::new()))
        .map(|f| f.id.clone())
        .collect()
}

fn reaches<'a>(
    edges: &HashMap<&'a FolderId, Vec<&'a FolderId>>,
    from: &'a FolderId,
    target: &FolderId,
    seen: &mut HashSet<&'a FolderId>,
) -> bool {
    edges
        .get(from)
        .into_iter()
        .flatten()
        .any(|next| *next == target || (seen.insert(next) && reaches(edges, next, target, seen)))
}

#[allow(clippy::trivially_copy_pass_by_ref)] // signature imposée par serde
fn is_false(b: &bool) -> bool {
    !*b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_are_parsed_and_printed_canonically() {
        let k = Hotkey::parse(" alt + ctrl+d ");
        assert_eq!(
            k,
            Some(Hotkey {
                modifiers: MOD_CONTROL | MOD_ALT,
                key: u32::from('D')
            })
        );
        assert_eq!(k.map(|k| k.to_string()).as_deref(), Some("Ctrl+Alt+D"));
        assert_eq!(
            Hotkey::parse("Win+F12").map(|k| k.to_string()).as_deref(),
            Some("Win+F12")
        );
        for bad in [
            "D",
            "Shift+D",
            "Ctrl+Ctrl+D",
            "Ctrl+D+E",
            "Ctrl+F25",
            "Ctrl+",
            "Ctrl+É",
        ] {
            assert_eq!(Hotkey::parse(bad), None, "{bad}");
        }
    }

    fn env(minute: u16, weekday: u8) -> Environment {
        Environment {
            minute,
            weekday,
            on_ac_power: true,
            displays: 1,
        }
    }

    #[test]
    fn conditions_follow_hours_days_power_and_displays() {
        let evening = Conditions {
            hours: Some(Hours {
                from: 22 * 60,
                to: 2 * 60,
            }),
            days: vec![5, 6],
            ..Conditions::default()
        };
        assert!(evening.allow(&env(23 * 60, 5)));
        assert!(evening.allow(&env(60, 6)), "après minuit");
        assert!(!evening.allow(&env(2 * 60, 6)), "fin exclue");
        assert!(!evening.allow(&env(23 * 60, 1)), "lundi");
        let desk = Conditions {
            on_ac_power: true,
            external_display: true,
            ..Conditions::default()
        };
        assert!(!desk.allow(&env(0, 1)), "un seul écran");
        let docked = Environment {
            displays: 2,
            ..env(0, 1)
        };
        assert!(desk.allow(&docked));
        assert!(!desk.allow(&Environment {
            on_ac_power: false,
            ..docked
        }));
        assert!(Conditions::default().allow(&env(0, 1)));
        assert!(
            !Conditions {
                days: vec![8],
                ..Conditions::default()
            }
            .is_valid()
        );
        let empty = Some(Hours { from: 60, to: 60 });
        assert!(
            !Conditions {
                hours: empty,
                ..Conditions::default()
            }
            .is_valid()
        );
    }
}
