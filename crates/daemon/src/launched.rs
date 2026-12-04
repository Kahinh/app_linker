//! Mémoire des processus lancés par App Linker, pour les fermer encore après un redémarrage
//! du résident (plantage, « Quitter », mise à jour). Écrite seulement quand cet ensemble
//! change, c'est-à-dire à un lancement ou à une fin de processus : aucune écriture périodique.
//!
//! Une ligne par processus : `pid`, date de création, origine (`a` App Linker, `r` à la
//! demande de l'utilisateur) et chemin de l'image, séparés par des tabulations.

use applinker_core::engine::{Launched, Origin, ProcessInfo, ProcessKey};

pub const FILE: &str = "launched.tsv";

pub fn encode<'a>(launched: impl Iterator<Item = (ProcessKey, &'a str, Origin)>) -> String {
    let mut text = String::new();
    for (key, image, origin) in launched {
        let origin = if origin == Origin::Requested {
            'r'
        } else {
            'a'
        };
        text += &format!("{}\t{}\t{origin}\t{image}\n", key.pid, key.created);
    }
    text
}

/// Lignes illisibles ignorées : au pire, un processus est vu comme ouvert par l'utilisateur.
pub fn decode(text: &str) -> Vec<Launched> {
    text.lines().filter_map(line).collect()
}

fn line(line: &str) -> Option<Launched> {
    let mut fields = line.splitn(4, '\t');
    let pid = fields.next()?.parse().ok()?;
    let created = fields.next()?.parse().ok()?;
    let origin = match fields.next()? {
        "a" => Origin::AppLinker,
        "r" => Origin::Requested,
        _ => return None,
    };
    let image = fields.next().filter(|i| !i.is_empty())?.to_owned();
    Some(Launched {
        process: ProcessInfo {
            key: ProcessKey { pid, created },
            image,
        },
        origin,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_garbage() {
        let key = ProcessKey {
            pid: 42,
            created: 7,
        };
        let text = encode(
            [
                (key, r"C:\Tools\Map.exe", Origin::AppLinker),
                (key, r"C:\A b\c.exe", Origin::Requested),
            ]
            .into_iter(),
        );
        let back = decode(&format!("{text}x\t1\ta\tz\n1\t2\tu\tz\n1\t2\ta\t\n"));
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].process.image, r"C:\Tools\Map.exe");
        assert_eq!(back[1].origin, Origin::Requested);
        assert_eq!(back[1].process.key, key);
    }
}
